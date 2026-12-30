//! TLS (032 FR-004). The configurations are in `options` and `shared`, and the connections in `crate::socket`. Here is the
//! OCSP response that the server staples (FR-011): when to ask for it, and which one to keep.
//!
//! Every time is in seconds since 1970.

pub(crate) mod options;
pub(crate) mod shared;

use std::cell::RefCell;
use std::fmt;

use rt_std_crypto::random::Pool;
use rt_x509::Certificate;
use rt_x509::ocsp::{CertId, Checked, Status, check, request, responder_urls};

use crate::NetError;
pub use options::identity;

const HOUR: i64 = 3600;
/// The time from one response to the request for the next one.
const REFRESH: i64 = 12 * HOUR;
/// The time to the next attempt after a failure.
const RETRY: i64 = HOUR;
/// The shortest time between two requests.
const SHORTEST: i64 = 60;

/// Random bytes, from the buffer of the core.
pub(crate) fn random<const N: usize>() -> Result<[u8; N], NetError> {
    thread_local! {
        static POOL: RefCell<Pool> = RefCell::new(Pool::new());
    }
    let wrong =
        |e| NetError { code: "ERR_TLS_CONFIG", syscall: "getrandom", message: format!("tls ERR_TLS_CONFIG: {e}") };
    POOL.with_borrow_mut(Pool::array).map_err(wrong)
}

/// Why there is no new response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The certificate asks for a staple, and it names no server to ask or comes without the certificate of its issuer.
    NoResponder,
    /// The server was not reached.
    Connection(String),
    /// The response is not one that a client accepts.
    Response(rt_x509::Error),
    /// The authority does not know the certificate.
    Unknown,
    /// The certificate was revoked at this time. No client accepts it, and it needs a new one.
    Revoked(i64),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoResponder => f.write_str("the certificate needs an OCSP response and does not say who gives it"),
            Error::Connection(text) => write!(f, "the OCSP server was not reached: {text}"),
            Error::Response(error) => write!(f, "the OCSP response is not valid: {error}"),
            Error::Unknown => f.write_str("the OCSP server does not know the certificate"),
            Error::Revoked(_) => f.write_str("the certificate is revoked"),
        }
    }
}

impl std::error::Error for Error {}

/// The response of one certificate.
#[derive(Clone, Debug)]
pub struct Stapler {
    id: CertId,
    issuer: Certificate,
    urls: Vec<String>,
    must_staple: bool,
    kept: Option<(Vec<u8>, Checked)>,
}

impl Stapler {
    /// The stapler of the first certificate of `chain`, or `None` when its authority has no OCSP.
    ///
    /// # Errors
    ///
    /// [`Error::NoResponder`], and [`Error::Response`] for the certificate of an issuer without a key.
    pub fn new(chain: &[Certificate]) -> Result<Option<Self>, Error> {
        let Some(first) = chain.first() else { return Ok(None) };
        let is_http = |url: &String| url.starts_with("http://") || url.starts_with("https://");
        let urls: Vec<String> = responder_urls(first).into_iter().filter(is_http).collect();
        let must_staple = first.must_staple();
        match chain.get(1) {
            Some(issuer) if !urls.is_empty() => {
                let id = CertId::new(first, issuer).map_err(Error::Response)?;
                Ok(Some(Self { id, issuer: issuer.clone(), urls, must_staple, kept: None }))
            }
            _ if must_staple => Err(Error::NoResponder),
            _ => Ok(None),
        }
    }

    /// The response for the clients, while it is current.
    #[must_use]
    pub fn response(&self, now: i64) -> Option<&[u8]> {
        let (response, checked) = self.kept.as_ref()?;
        (now <= checked.current_until()).then_some(response)
    }

    /// Asks the servers of the authority in order until one says that the certificate is good. `send` posts a request of
    /// the type `application/ocsp-request` to a URL and gives the body of the response. After a failure the last response
    /// stays, unless the certificate is revoked.
    ///
    /// # Errors
    ///
    /// That of the last server. A revoked certificate ends the search.
    pub async fn refresh(
        &mut self,
        now: i64,
        send: impl AsyncFn(&str, Vec<u8>) -> Result<Vec<u8>, String>,
    ) -> Result<(), Error> {
        let mut last = Error::NoResponder;
        for url in &self.urls {
            match send(url, request(&self.id)).await {
                Err(error) => last = Error::Connection(error),
                Ok(response) => match check(&response, &self.id, &self.issuer, now) {
                    Err(error) => last = Error::Response(error),
                    Ok(Checked { status: Status::Unknown, .. }) => last = Error::Unknown,
                    Ok(Checked { status: Status::Revoked(at), .. }) => {
                        self.kept = None;
                        return Err(Error::Revoked(at));
                    }
                    Ok(checked) => {
                        self.keep(response, checked);
                        return Ok(());
                    }
                },
            }
        }
        Err(last)
    }

    /// Keeps the newer of two responses. They come without TLS, so anyone on the way can send an old one.
    fn keep(&mut self, response: Vec<u8>, checked: Checked) {
        if self.kept.as_ref().is_none_or(|(_, kept)| kept.this_update <= checked.this_update) {
            self.kept = Some((response, checked));
        }
    }

    /// When to call [`Stapler::refresh`] again after `result`: 12 hours later, or half of what is left of a response that
    /// ends before a day, and one hour after a failure.
    #[must_use]
    pub fn next(&self, now: i64, result: &Result<(), Error>) -> i64 {
        let left = self.kept.as_ref().map_or(0, |(_, checked)| checked.current_until().saturating_sub(now));
        now + if result.is_ok() { REFRESH.min(left / 2).max(SHORTEST) } else { RETRY }
    }

    /// Whether `error` is an error in the log and not a warning: a client refuses the certificate without a response, or
    /// it is revoked.
    #[must_use]
    pub fn is_error(&self, error: &Error) -> bool {
        self.must_staple || matches!(error, Error::Revoked(_))
    }
}
