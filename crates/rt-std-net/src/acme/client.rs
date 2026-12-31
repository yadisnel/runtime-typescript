//! The conversation with the authority (RFC 8555, section 7).

use std::cell::RefCell;
use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_json_core::{Value, parse, to_string};
use rt_x509::csr::CertificateRequest;
use rt_x509::ext::GeneralName;
use rt_x509::{Certificate, Name, PrivateKey, verify_hostname};

use super::challenges::{Kind, Proof};
use super::jose::{AccountKey, External, Identity, base64url, object};
use super::{Error, Problem};
use crate::date;

/// The times a request is sent when the authority does not take its nonce.
const NONCES: usize = 5;
/// The first wait for an authority that is working, and the longest one.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// How long the client waits for each step.
const PATIENCE: Duration = Duration::from_secs(300);

const PENDING: &str = "pending";
const PROCESSING: &str = "processing";
const READY: &str = "ready";
const VALID: &str = "valid";

/// The method of a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `HEAD`.
    Head,
    /// `POST` with the type `application/jose+json`.
    Post,
}

/// A request to the authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The method.
    pub method: Method,
    /// The URL, always `https:`.
    pub url: String,
    /// The body of a `POST`.
    pub body: String,
}

/// A response of the authority.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    /// The status.
    pub status: u16,
    /// The names and the values of the headers.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(header, _)| header.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
    }

    /// `Retry-After`, which has seconds or a date (RFC 9110, section 10.2.3).
    fn retry_after(&self) -> Option<Duration> {
        let text = self.header("retry-after")?;
        if let Ok(seconds) = text.parse() {
            return Some(Duration::from_secs(seconds));
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let then = date::read(text, i64::try_from(now).ok()?)?;
        Some(Duration::from_secs(u64::try_from(then).unwrap_or(0).saturating_sub(now)))
    }

    fn json(&self) -> Result<Value, Error> {
        parse(&self.body).map_err(|_| Error::Response("is not JSON"))
    }

    fn problem(&self) -> Problem {
        let problem = self.json().map(|value| Problem::read(&value));
        let mut problem = problem.unwrap_or_else(|_| Problem::read(&Value::Null));
        problem.status = self.status;
        problem.retry_after = self.retry_after();
        problem
    }
}

/// What the client needs from the outside.
pub trait Host {
    /// Sends a request over TLS, with a limit of time and of length for the response, and without following redirects.
    /// The error is the reason why there is no response.
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, String>>;

    /// Waits.
    fn sleep(&self, time: Duration) -> impl Future<Output = ()>;
}

/// Who shows the proofs to the authority.
pub trait Solver {
    /// The kinds it can show, the best one first.
    fn kinds(&self) -> &[Kind];

    /// Makes every core of the server show the proof. The error is the reason why it cannot.
    fn show(&self, proof: &Proof) -> impl Future<Output = Result<(), String>>;

    /// Stops showing the proof.
    fn hide(&self, proof: &Proof) -> impl Future<Output = ()>;
}

/// A new certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    /// The certificate and those that sign it, in PEM.
    pub chain: String,
    /// The start of its validity, in seconds since 1970.
    pub not_before: i64,
    /// The end of its validity.
    pub not_after: i64,
}

/// An account in an authority.
#[derive(Debug)]
pub struct Client<H> {
    host: H,
    key: AccountKey,
    account: String,
    new_nonce: String,
    new_order: String,
    nonce: RefCell<Option<String>>,
}

/// The text `name` of a document.
fn text<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

/// A URL of the authority. A key never signs for a server without TLS.
fn secure(url: Option<&str>) -> Result<String, Error> {
    url.filter(|url| url.starts_with("https://")).map(str::to_owned).ok_or(Error::Response("lacks a URL of https:"))
}

fn status(value: &Value) -> &str {
    text(value, "status").unwrap_or_default()
}

/// The reason in the document of an order, an authorization or a challenge that failed.
fn reason(value: &Value) -> String {
    let problem = value.get("error").map(Problem::read);
    problem
        .map_or_else(|| format!("it is {}", status(value)), |problem| format!("{}: {}", problem.kind, problem.detail))
}

impl<H: Host> Client<H> {
    /// The account of `key` in the authority of `directory`, which makes it when it is new. This accepts its terms of
    /// service.
    ///
    /// # Errors
    ///
    /// Those of the authority, and [`Error::ExternalAccount`].
    pub async fn open(
        host: H,
        directory: &str,
        key: AccountKey,
        email: Option<&str>,
        external: Option<&External>,
    ) -> Result<Self, Error> {
        let request = Request { method: Method::Get, url: secure(Some(directory))?, body: String::new() };
        let response = host.send(request).await.map_err(Error::Connection)?;
        if response.status != 200 {
            return Err(Error::Refused(response.problem()));
        }
        let directory = response.json()?;
        let url = |name| secure(text(&directory, name));
        let new_account = url("newAccount")?;
        let (new_nonce, new_order) = (url("newNonce")?, url("newOrder")?);
        let mut client = Self { host, key, account: String::new(), new_nonce, new_order, nonce: RefCell::default() };

        let mut payload = rt_json_core::Object::new();
        payload.insert("termsOfServiceAgreed", true);
        if let Some(email) = email {
            payload.insert("contact", vec![Value::from(format!("mailto:{email}"))]);
        }
        let needed = directory.get("meta").and_then(|meta| meta.get("externalAccountRequired"));
        match external {
            Some(external) => {
                payload.insert("externalAccountBinding", client.key.bind(external, &new_account)?);
            }
            None if needed.and_then(Value::as_bool) == Some(true) => return Err(Error::ExternalAccount),
            None => {}
        }
        let response = client.post(&new_account, Some(&payload.into())).await?;
        client.account = secure(response.header("location"))?;
        Ok(client)
    }

    /// A nonce, that of the last response or a new one.
    async fn nonce(&self) -> Result<String, Error> {
        if let Some(nonce) = self.nonce.take() {
            return Ok(nonce);
        }
        let request = Request { method: Method::Head, url: self.new_nonce.clone(), body: String::new() };
        let response = self.host.send(request).await.map_err(Error::Connection)?;
        response.header("replay-nonce").map(str::to_owned).ok_or(Error::Response("lacks a nonce"))
    }

    /// Sends a signed request, or asks for a document when there is no `payload`.
    async fn post(&self, url: &str, payload: Option<&Value>) -> Result<Response, Error> {
        let url = secure(Some(url))?;
        let payload = payload.map_or(Ok(String::new()), to_string).map_err(|_| Error::Response("has no JSON form"))?;
        let who = if self.account.is_empty() { Identity::Key } else { Identity::Account(&self.account) };
        let mut last = Error::Response("lacks a nonce");
        for _ in 0..NONCES {
            let body = self.key.sign(who, &self.nonce().await?, &url, &payload)?;
            let request = Request { method: Method::Post, url: url.clone(), body };
            let response = self.host.send(request).await.map_err(Error::Connection)?;
            self.nonce.replace(response.header("replay-nonce").map(str::to_owned));
            if matches!(response.status, 200..=299) {
                return Ok(response);
            }
            let problem = response.problem();
            let old = problem.kind == "badNonce";
            last = Error::Refused(problem);
            if !old {
                break;
            }
        }
        Err(last)
    }

    /// Asks for the document at `url` until its status is not one of `working`.
    async fn settled(&self, url: &str, working: &[&str]) -> Result<Value, Error> {
        let (mut waited, mut wait) = (Duration::ZERO, FIRST_WAIT);
        loop {
            let response = self.post(url, None).await?;
            let value = response.json()?;
            if !working.contains(&status(&value)) {
                return Ok(value);
            }
            let time = response.retry_after().unwrap_or(wait).clamp(FIRST_WAIT, LONGEST_WAIT);
            waited += time;
            if waited > PATIENCE {
                return Err(Error::TimedOut);
            }
            self.host.sleep(time).await;
            wait = (2 * wait).min(LONGEST_WAIT);
        }
    }

    /// Asks for a certificate of `key` for `domains`, whose proofs `solver` shows.
    ///
    /// # Errors
    ///
    /// Those of the authority. [`Error::Domain`] names the domain that was not validated.
    pub async fn obtain(&self, domains: &[String], key: &PrivateKey, solver: &impl Solver) -> Result<Issued, Error> {
        // Neither of the two kinds of proof is valid for every name under a domain (RFC 8555, section 7.1.3).
        if let Some(domain) = domains.iter().find(|domain| domain.starts_with("*.")) {
            return Err(domain_error(domain, "a certificate for every name under it needs a proof in the DNS".into()));
        }
        let names = domains.iter().map(|name| object([("type", "dns".into()), ("value", name.as_str().into())]));
        let payload = object([("identifiers", names.collect::<Vec<_>>().into())]);
        let response = self.post(&self.new_order, Some(&payload)).await?;
        let url = secure(response.header("location"))?;
        let order = response.json()?;
        let proofs = order.get("authorizations").and_then(Value::as_array);
        for proof in proofs.ok_or(Error::Response("lacks the authorizations"))? {
            self.authorize(&secure(proof.as_str())?, solver).await?;
        }
        let order = self.settled(&url, &[PENDING]).await?;
        let mut order = if status(&order) == READY {
            let names: Vec<_> = domains.iter().cloned().map(GeneralName::Dns).collect();
            let csr = CertificateRequest::build(&Name::build(&[]), key, &names).map_err(|_| Error::Key)?;
            let payload = object([("csr", base64url(csr.der()).into())]);
            self.post(&secure(text(&order, "finalize"))?, Some(&payload)).await?.json()?
        } else {
            order
        };
        if [PROCESSING, READY].contains(&status(&order)) {
            order = self.settled(&url, &[PROCESSING, READY]).await?;
        }
        if status(&order) != VALID {
            return Err(domain_error(&domains.join(", "), reason(&order)));
        }
        let chain = self.post(&secure(text(&order, "certificate"))?, None).await?.body;
        check(chain, domains, key)
    }

    /// Proves one domain, unless the authority remembers it.
    async fn authorize(&self, url: &str, solver: &impl Solver) -> Result<(), Error> {
        let document = self.post(url, None).await?.json()?;
        let domain = document.get("identifier").and_then(|identifier| text(identifier, "value"));
        let domain = domain.ok_or(Error::Response("lacks the domain"))?;
        match status(&document) {
            VALID => return Ok(()),
            PENDING => {}
            _ => return Err(domain_error(domain, reason(&document))),
        }
        let offered = document.get("challenges").and_then(Value::as_array).unwrap_or_default();
        let find = |kind: Kind| offered.iter().find(|offer| text(offer, "type") == Some(kind.name()));
        let found = solver.kinds().iter().find_map(|kind| find(*kind).map(|offer| (*kind, offer)));
        let (kind, offer) = found.ok_or_else(|| domain_error(domain, "no kind of proof fits both sides".into()))?;
        let token = text(offer, "token").filter(|token| is_token(token)).ok_or(Error::Response("lacks a token"))?;
        let ready = secure(text(offer, "url"))?;
        let authorization = self.key.authorization(token);
        let proof = Proof { kind, domain: domain.to_owned(), token: token.to_owned(), authorization };
        let shown = solver.show(&proof).await.map_err(|error| domain_error(domain, error));
        let result = match shown {
            Ok(()) => self.validated(url, &ready).await,
            Err(error) => Err(error),
        };
        solver.hide(&proof).await;
        let document = result?;
        if status(&document) == VALID {
            return Ok(());
        }
        let tried = document.get("challenges").and_then(Value::as_array).unwrap_or_default();
        let failed = tried.iter().find(|tried| tried.get("error").is_some()).unwrap_or(&document);
        Err(domain_error(domain, reason(failed)))
    }

    /// Tells the authority to look for the proof, and waits for the result.
    async fn validated(&self, url: &str, ready: &str) -> Result<Value, Error> {
        self.post(ready, Some(&object([]))).await?;
        self.settled(url, &[PENDING]).await
    }
}

fn domain_error(domain: &str, detail: String) -> Error {
    Error::Domain { domain: domain.to_owned(), detail }
}

/// Whether a token has only the characters of base64url, so it is safe in a path (RFC 8555, section 8.3).
fn is_token(token: &str) -> bool {
    !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Checks that the certificate is the one that was asked for.
fn check(chain: Vec<u8>, domains: &[String], key: &PrivateKey) -> Result<Issued, Error> {
    let chain = String::from_utf8(chain).map_err(|_| Error::Response("is not a certificate in PEM"))?;
    let certificates = Certificate::from_pem_all(&chain).unwrap_or_default();
    let first = certificates.first().ok_or(Error::Response("is not a certificate in PEM"))?;
    if first.public_key != key.public_key() || domains.iter().any(|domain| verify_hostname(first, domain).is_err()) {
        return Err(Error::Response("has a certificate of another key or for other domains"));
    }
    Ok(Issued { not_before: first.not_before, not_after: first.not_after, chain })
}
