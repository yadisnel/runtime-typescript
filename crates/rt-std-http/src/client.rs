//! The client of `rt:http`: the connections of a core, where they may go and through which proxy. The redirects, the
//! retries of the program and the cookies are in `std/http/client/`.

pub mod calls;
pub mod events;
mod h1;
mod h2;
pub mod policy;
mod pool;
pub mod proxy;
pub mod socket;
pub mod upload;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use rt_std_net::link::{Check, Limit, Link};
use rt_std_net::{ClientOptions, NetError};

use policy::Policy;
use pool::{Place, Pool};
use proxy::{Proxies, Proxy};
use upload::{Side, Upload};

const HOST: &str = "host";
const HTTP2: &str = "h2";
const HTTP1: &str = "http/1.1";
/// The most bytes of the answer of a proxy to `CONNECT`.
const MAX_CONNECT: usize = 16 << 10;
/// How many times a request that a server refuses goes again at once.
const MAX_REFUSALS: u32 = 3;

/// How a client works.
#[derive(Clone, Debug)]
pub struct Options {
    /// The options of TLS. The client chooses the protocols.
    pub tls: ClientOptions,
    /// Whether it may use HTTP/2.
    pub http2: bool,
    /// The most connections with a server.
    pub max_connections: usize,
    /// How long a connection waits for another request.
    pub idle: Duration,
    /// How long a connection may take, with its TLS.
    pub connect: Option<Duration>,
    /// The proxies.
    pub proxies: Proxies,
    /// Where the requests may go.
    pub policy: Policy,
}

/// The defaults of the contract.
impl Default for Options {
    fn default() -> Self {
        Self {
            tls: ClientOptions::default(),
            http2: true,
            max_connections: 64,
            idle: Duration::from_secs(90),
            connect: Some(Duration::from_secs(10)),
            proxies: Proxies::default(),
            policy: Policy::default(),
        }
    }
}

/// The body of a request.
#[derive(Clone, Debug)]
pub enum Content {
    /// All of it, empty for none. Whoever may send it again keeps it too.
    Whole(Arc<Vec<u8>>),
    /// What the program gives a part at a time, which goes once.
    Parts(Rc<Upload>),
}

impl Content {
    /// Whether the request may go on another connection: the server had no part of the body.
    fn goes_again(&self) -> bool {
        match self {
            Self::Whole(_) => true,
            Self::Parts(upload) => upload.goes_again(),
        }
    }
}

/// A request, whose fields have been checked.
#[derive(Clone, Debug)]
pub struct Request {
    /// The method.
    pub method: String,
    /// Whether the URL is of HTTPS.
    pub is_tls: bool,
    /// The host of the URL, with brackets when it is an IPv6 address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path of the URL with its query.
    pub path: String,
    /// The fields, without those of the connection nor the length of the body, which the client adds.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Content,
    /// The host whose redirect asks for the request, if any.
    pub redirected_from: Option<String>,
}

impl Request {
    /// The host with its port when it is not the one of the scheme.
    fn authority(&self) -> String {
        let usual = if self.is_tls { 443 } else { 80 };
        if self.port == usual { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }

    /// The value of the field `Host`: the one that the program gives, or the place of the URL.
    fn host_field(&self) -> String {
        let given = self.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(HOST));
        given.map_or_else(|| self.authority(), |(_, host)| host.clone())
    }

    /// Whether sending it twice does the same as once (RFC 9110, section 9.2.2).
    fn is_idempotent(&self) -> bool {
        matches!(&*self.method, "GET" | "HEAD" | "OPTIONS" | "PUT" | "DELETE" | "TRACE")
    }
}

/// The start of an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The status.
    pub status: u16,
    /// The reason of HTTP/1.1, which HTTP/2 does not have.
    pub reason: String,
    /// The fields, in order.
    pub headers: Vec<(String, String)>,
}

/// The body of an answer. Dropping it before its end stops the answer, and also a body of the request that still goes.
#[derive(Debug)]
pub struct Body {
    _upload: Option<Side>,
    kind: Kind,
    limit: Limit,
}

#[derive(Debug)]
enum Kind {
    Http1(Box<h1::Body>),
    Http2(h2::Body),
}

impl Body {
    /// The next bytes, none at the end.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the connection, of the protocol or of the limit of the request.
    pub async fn next(&mut self) -> Result<Vec<u8>, NetError> {
        match &mut self.kind {
            Kind::Http1(body) => self.limit.on("read", body.next()).await,
            Kind::Http2(body) => self.limit.on("read", body.next()).await,
        }
    }
}

/// A request that failed.
struct Failure {
    error: NetError,
    /// Whether the server did nothing with it, for sure or because the connection had waited too long.
    again: Again,
}

/// Whether a request may go again on another connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Again {
    Never,
    /// If doing it twice is the same as once.
    Idempotent,
    /// The server did not take it.
    Always,
}

impl From<NetError> for Failure {
    fn from(error: NetError) -> Self {
        Self { error, again: Again::Never }
    }
}

/// An answer that breaks the protocol.
fn broken(what: impl std::fmt::Display) -> NetError {
    let code = "ERR_HTTP_PROTOCOL";
    NetError { code, syscall: "read", message: format!("read {code}: {what}") }
}

/// How many connections a client has, and how it used them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// The connections.
    pub open: usize,
    /// Those that no request uses.
    pub idle: usize,
    /// The requests.
    pub requests: u64,
    /// The requests that used a connection of another one.
    pub reused: u64,
}

/// A client, with its connections of a core.
#[derive(Clone, Debug)]
pub struct Client {
    options: Rc<Options>,
    pool: Rc<Pool>,
}

impl Client {
    /// A client without connections.
    #[must_use]
    pub fn new(options: Options) -> Self {
        let pool = Rc::new(Pool::new(options.max_connections.max(1), options.idle));
        Self { options: Rc::new(options), pool }
    }

    /// The connections of now, and the requests since the start.
    #[must_use]
    pub fn stats(&self) -> Stats {
        self.pool.stats()
    }

    /// Closes the connections that no request uses.
    pub fn close(&self) {
        self.pool.close();
    }

    /// Sends a request and gives the head of its answer when it has come, and what reads its body, for which the limit goes on.
    ///
    /// # Errors
    ///
    /// The [`NetError`] of the policy, of the connection, of the protocol or of the limit.
    pub async fn send(&self, request: &Request, limit: Option<Duration>) -> Result<(Head, Body), NetError> {
        let blocked = |why| NetError {
            code: "ERR_DESTINATION_BLOCKED",
            syscall: "connect",
            message: format!("connect ERR_DESTINATION_BLOCKED {}: {why}", request.host),
        };
        let from = request.redirected_from.as_deref();
        self.options.policy.check_target(request.is_tls, &request.host, from).map_err(blocked)?;
        let limit = Limit::after(limit);
        // Whatever ends the request stops its body.
        let upload = match &request.body {
            Content::Whole(_) => None,
            Content::Parts(upload) => Some(Side::of(upload)),
        };
        let (head, kind) = limit.on("request", self.attempt(request)).await?;
        Ok((head, Body { _upload: upload, kind, limit }))
    }

    /// Sends a request, again when the connection that it used had ended before.
    async fn attempt(&self, request: &Request) -> Result<(Head, Kind), NetError> {
        let place = Place::of(request);
        let mut refusals = 0;
        loop {
            let (taken, was_used) = self.pool.take(&place, || Box::pin(self.connect(request))).await?;
            let sent = match taken {
                pool::Taken::Http1(lease) => h1::send(lease, request, self.proxy_of_plain(request)).await,
                pool::Taken::Http2(shared) => h2::send(&shared, request).await,
            };
            match sent {
                Ok(answer) => return Ok(answer),
                Err(Failure { again: Again::Always, .. }) if refusals < MAX_REFUSALS && request.body.goes_again() => {
                    refusals += 1;
                }
                Err(Failure { again: Again::Idempotent, .. })
                    if was_used && request.is_idempotent() && request.body.goes_again() => {}
                Err(failure) => return Err(failure.error),
            }
        }
    }

    fn proxy_of(&self, request: &Request) -> Option<&Proxy> {
        self.options.proxies.of(request.is_tls, &request.host, request.port)
    }

    /// The proxy that gets the request itself, and not a tunnel.
    fn proxy_of_plain(&self, request: &Request) -> Option<&Proxy> {
        self.proxy_of(request).filter(|_| !request.is_tls)
    }

    /// Makes a connection for a request, and says whether it speaks HTTP/2.
    async fn connect(&self, request: &Request) -> Result<(Link, bool), NetError> {
        let limit = Limit::after(self.options.connect);
        let host = request.host.trim_start_matches('[').trim_end_matches(']');
        let link = if let Some(proxy) = self.proxy_of(request) {
            // The proxy is of whoever runs the program, so the policy says nothing of it.
            self.connect_through(proxy, request, limit).await?
        } else {
            let policy = self.options.policy.clone();
            let check: Check = Rc::new(move |address| policy.check_address(address).map_err(|why| why.to_string()));
            Link::connect(host, request.port, limit, Some(check)).await?
        };
        if !request.is_tls {
            return Ok((link, false));
        }
        let protocols: &[&str] = if self.options.http2 { &[HTTP2, HTTP1] } else { &[HTTP1] };
        let alpn = protocols.iter().map(ToString::to_string).collect();
        let link = link.secure(host, ClientOptions { alpn, ..self.options.tls.clone() }, limit).await?;
        let is_http2 = link.protocol() == Some(HTTP2.as_bytes());
        Ok((link, is_http2))
    }

    async fn connect_through(&self, proxy: &Proxy, request: &Request, limit: Limit) -> Result<Link, NetError> {
        let mut link = Link::connect(&proxy.host, proxy.port, limit, None).await?;
        if proxy.is_tls {
            let options = ClientOptions { alpn: vec![HTTP1.to_owned()], ..ClientOptions::default() };
            link = link.secure(&proxy.host, options, limit).await?;
        }
        if request.is_tls {
            let opened = limit.on("connect", h1::open_tunnel(&link, proxy, &request.host, request.port)).await;
            if let Err(error) = opened {
                link.close().await;
                return Err(error);
            }
        }
        Ok(link)
    }
}
