//! The requests to a certificate authority: those of ACME, over TLS, and those of OCSP.

use std::time::Duration;

use rt_std_net::ClientOptions;
use rt_std_net::acme::{Host, Method, Request, Response};
use rt_std_net::link::sleep;
use rt_std_web::url::{Part, Url};

use crate::client::policy::Policy;
use crate::client::{self, Client, Content, Head, Options};

/// How long an answer may take, with its connection.
const TIMEOUT: Duration = Duration::from_secs(30);
/// The most bytes of an answer. A chain of certificates has some thousands.
const MAX_ANSWER: usize = 1 << 20;
/// What every client of ACME says of itself (RFC 8555, section 6.1).
const USER_AGENT: &str = "rt";

/// The client of a certificate authority in a core.
#[derive(Clone, Debug)]
pub struct Authority {
    client: Client,
}

impl Authority {
    /// The client of an authority whose own certificate the system knows, or the PEM of `ca` signs.
    #[must_use]
    pub fn new(ca: String) -> Self {
        // Whoever runs the program chooses the authority, which may be in a private network.
        let policy = Policy { allow_private: true, ..Policy::default() };
        let tls = ClientOptions { ca, ..ClientOptions::default() };
        Self { client: Client::new(Options { tls, policy, ..Options::default() }) }
    }

    /// Posts a request of OCSP and gives the body of the response, for [`rt_std_net::tls::Stapler::refresh`].
    ///
    /// # Errors
    ///
    /// Why there is no response.
    pub async fn ask_ocsp(&self, url: &str, body: Vec<u8>) -> Result<Vec<u8>, String> {
        let (head, body) = self.exchange("POST", url, Some("application/ocsp-request"), body).await?;
        if head.status == 200 { Ok(body) } else { Err(format!("the server of OCSP answered {}", head.status)) }
    }

    async fn exchange(
        &self,
        method: &str,
        url: &str,
        content_type: Option<&str>,
        body: Vec<u8>,
    ) -> Result<(Head, Vec<u8>), String> {
        let request = request(method, url, content_type, body).ok_or_else(|| format!("{url} is not a URL of HTTP"))?;
        let (head, mut body) = self.client.send(&request, Some(TIMEOUT)).await.map_err(|error| error.to_string())?;
        let mut whole = Vec::new();
        loop {
            let part = body.next().await.map_err(|error| error.to_string())?;
            if part.is_empty() {
                return Ok((head, whole));
            }
            if whole.len() + part.len() > MAX_ANSWER {
                return Err(format!("the answer of {url} has more than {MAX_ANSWER} bytes"));
            }
            whole.extend(part);
        }
    }
}

fn request(method: &str, url: &str, content_type: Option<&str>, body: Vec<u8>) -> Option<client::Request> {
    let url = Url::parse(url, None)?;
    let is_tls = match &*url.part(Part::Protocol) {
        "https:" => true,
        "http:" => false,
        _ => return None,
    };
    let mut headers = vec![("User-Agent".to_owned(), USER_AGENT.to_owned())];
    headers.extend(content_type.map(|kind| ("Content-Type".to_owned(), kind.to_owned())));
    Some(client::Request {
        method: method.to_owned(),
        is_tls,
        host: url.part(Part::Hostname),
        port: url.port()?,
        path: url.part(Part::Pathname) + &url.part(Part::Search),
        headers,
        body: Content::Whole(body.into()),
        redirected_from: None,
    })
}

impl Host for Authority {
    async fn send(&self, request: Request) -> Result<Response, String> {
        let (method, content_type) = match request.method {
            Method::Get => ("GET", None),
            Method::Head => ("HEAD", None),
            Method::Post => ("POST", Some("application/jose+json")),
        };
        let (head, body) = self.exchange(method, &request.url, content_type, request.body.into_bytes()).await?;
        Ok(Response { status: head.status, headers: head.headers, body })
    }

    async fn sleep(&self, time: Duration) {
        sleep(time).await;
    }
}
