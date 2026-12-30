//! A client of HTTP/1.1 for the command line, one request at a time: it talks to the registry (061) over TLS, or
//! without it to one of this machine or of a private network.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_http_proto::http1::{Limits, Request, Response, ResponseReader};
use rt_random::Source;
use rt_tls::{ClientConfig, Connection, ENTROPY_LEN, Trust, Version};

/// How long to wait for a connection, and for each piece of an answer.
const PATIENCE: Duration = Duration::from_secs(30);
/// How many times an answer may send the client to another address.
const MAX_REDIRECTS: usize = 5;
/// The bytes read at once.
const PIECE: usize = 64 << 10;

/// An address: `https://registry.example:8443/base`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// Whether it goes over TLS.
    pub is_secure: bool,
    /// The host.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path and the query, which start with `/`.
    pub target: String,
}

impl Address {
    /// The address of a text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (is_secure, rest) = match text.strip_prefix("https://") {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix("http://")?),
        };
        let (host, target) = rest.find(['/', '?']).map_or((rest, ""), |at| rest.split_at(at));
        // The port is what follows the last colon, unless that one is of an IPv6 address.
        let (host, port) = match host.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
            _ => (host, if is_secure { 443 } else { 80 }),
        };
        let is_host = !host.is_empty() && !host.contains('@') && host.bytes().all(|b| b.is_ascii_graphic());
        if !is_host || !target.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        let slash = if target.starts_with('/') { "" } else { "/" };
        Some(Self { is_secure, host: host.to_owned(), port, target: format!("{slash}{target}") })
    }

    /// The host as the `Host` field has it.
    fn authority(&self) -> String {
        let usual = if self.is_secure { 443 } else { 80 };
        if self.port == usual { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }

    fn is_same_place(&self, other: &Self) -> bool {
        (self.is_secure, &self.host, self.port) == (other.is_secure, &other.host, other.port)
    }

    /// Where a `Location` field of an answer from here leads. It may not leave TLS.
    fn follow(&self, location: &str) -> Option<Self> {
        if location.starts_with('/') && !location.starts_with("//") {
            return Some(Self { target: location.to_owned(), ..self.clone() });
        }
        Self::parse(location).filter(|next| next.is_secure || !self.is_secure)
    }
}

/// An open connection.
struct Link {
    address: Address,
    stream: TcpStream,
    tls: Option<Box<Connection>>,
}

impl Link {
    fn open(address: &Address, config: &Arc<ClientConfig>, patience: Duration) -> Result<Self, String> {
        let host = address.host.trim_start_matches('[').trim_end_matches(']');
        let mut last = format!("`{host}` has no address");
        let found = (host, address.port).to_socket_addrs().map_err(|error| format!("cannot find `{host}`: {error}"))?;
        for place in found {
            match TcpStream::connect_timeout(&place, PATIENCE) {
                Ok(stream) => {
                    let wait = stream.set_read_timeout(Some(patience));
                    wait.map_err(|error| format!("cannot talk to `{host}`: {error}"))?;
                    return Self::ready(address, stream, config, host);
                }
                Err(error) => last = format!("cannot connect to `{host}`: {error}"),
            }
        }
        Err(last)
    }

    fn ready(address: &Address, stream: TcpStream, config: &Arc<ClientConfig>, host: &str) -> Result<Self, String> {
        let failed = |error: io::Error| format!("cannot talk to `{host}`: {error}");
        stream.set_write_timeout(Some(PATIENCE)).map_err(failed)?;
        stream.set_nodelay(true).map_err(failed)?;
        let tls = if address.is_secure {
            let entropy: [u8; ENTROPY_LEN] = Source::os().bytes().map_err(failed)?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            let now = i64::try_from(now.as_millis()).unwrap_or(i64::MAX);
            let tls = Connection::client(Arc::clone(config), Some(host), now, &entropy, None);
            Some(Box::new(tls.map_err(|error| format!("cannot talk to `{host}`: {error}"))?))
        } else {
            None
        };
        Ok(Self { address: address.clone(), stream, tls })
    }

    /// Sends some bytes, once the handshake is over.
    fn send(&mut self, bytes: &[u8]) -> Result<(), String> {
        while self.tls.as_ref().is_some_and(|tls| tls.is_handshaking()) {
            if self.receive()?.is_none() {
                return Err("the other side closed the connection".to_owned());
            }
        }
        let Some(tls) = &mut self.tls else { return self.stream.write_all(bytes).map_err(|error| error.to_string()) };
        tls.write(bytes).map_err(|error| error.to_string())?;
        self.flush()
    }

    /// Writes what TLS has ready.
    fn flush(&mut self) -> Result<(), String> {
        let out = self.tls.as_mut().map(|tls| tls.take_output()).unwrap_or_default();
        self.stream.write_all(&out).map_err(|error| error.to_string())
    }

    /// The next bytes, which may be none during the handshake; nothing at the end.
    fn receive(&mut self) -> Result<Option<Vec<u8>>, String> {
        self.flush()?;
        let mut piece = vec![0; PIECE];
        let count = self.stream.read(&mut piece).map_err(|error| error.to_string())?;
        piece.truncate(count);
        let Some(tls) = &mut self.tls else { return Ok((count > 0).then_some(piece)) };
        if count == 0 {
            // Without the farewell of TLS, somebody on the way may have cut the answer.
            return if tls.peer_closed() { Ok(None) } else { Err("the connection was cut".to_owned()) };
        }
        let fed = tls.feed(&piece);
        let text = tls.read();
        let is_over = text.is_empty() && tls.peer_closed();
        // An alert says to the other side what was wrong.
        self.flush()?;
        fed.map_err(|error| error.to_string())?;
        Ok((!is_over).then_some(text))
    }

    fn ask(&mut self, request: &Request, max_body: usize) -> Result<Response, String> {
        self.send(&request.encode().map_err(|error| error.to_string())?)?;
        let mut reader = ResponseReader::for_method(&request.method, Limits { max_body, ..Limits::default() });
        loop {
            let answer = match self.receive()? {
                Some(bytes) => reader.feed(&bytes),
                None => reader.finish().map(Some),
            };
            if let Some(answer) = answer.map_err(|error| error.to_string())? {
                return Ok(answer);
            }
        }
    }
}

/// The client: it keeps the last connection for the next request.
pub struct Client {
    config: Arc<ClientConfig>,
    kept: Option<Link>,
    patience: Duration,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// A client that trusts the authorities that the browsers trust.
    ///
    /// # Errors
    ///
    /// When the list of authorities cannot be read.
    pub fn new() -> Result<Self, String> {
        let anchors = rt_roots::anchors().map_err(|error| format!("cannot read the authorities: {error}"))?;
        Ok(Self::trusting(Trust { limits: rt_roots::limits(), ..Trust::anchors(anchors) }))
    }

    /// A client with other authorities.
    #[must_use]
    pub fn trusting(trust: Trust) -> Self {
        let config = ClientConfig { min_version: Version::Tls12, ..ClientConfig::new(trust) };
        Self { config: Arc::new(config), kept: None, patience: PATIENCE }
    }

    /// The client, which waits this long for each piece of an answer.
    #[must_use]
    pub fn waiting(self, patience: Duration) -> Self {
        Self { patience, ..self }
    }

    /// Sends a request, whose target and `Host` are those of the address, and follows the redirections of a `GET`.
    /// `Authorization` does not go to another place. A request without `User-Agent` has that of rt.
    ///
    /// # Errors
    ///
    /// Why there is no answer. A status is not an error.
    pub fn send(&mut self, address: &str, request: &Request, max_body: usize) -> Result<Response, String> {
        let mut address = Address::parse(address).ok_or_else(|| format!("`{address}` is not an address of HTTP"))?;
        let mut headers = request.headers.clone();
        for _ in 0..=MAX_REDIRECTS {
            let host = ("Host".to_owned(), address.authority());
            let agent = ("User-Agent".to_owned(), format!("rt/{}", env!("CARGO_PKG_VERSION")));
            let has_agent = headers.iter().any(|(name, _)| name.eq_ignore_ascii_case(&agent.0));
            let own = [Some(host), (!has_agent).then_some(agent)].into_iter().flatten();
            let one = Request {
                method: request.method.clone(),
                target: address.target.clone(),
                headers: own.chain(headers.iter().cloned()).collect(),
                body: request.body.clone(),
            };
            let answer = self.once(&address, &one, max_body)?;
            let is_moved = matches!(answer.status, 301 | 302 | 303 | 307 | 308) && request.method == "GET";
            let Some(location) = answer.header("location").filter(|_| is_moved) else { return Ok(answer) };
            let next = address.follow(location).ok_or_else(|| format!("`{location}` is not a place to go on to"))?;
            if !next.is_same_place(&address) {
                headers.retain(|(name, _)| !name.eq_ignore_ascii_case("authorization"));
            }
            address = next;
        }
        Err("the answers lead from one address to another without an end".to_owned())
    }

    /// Sends one request, through the last connection when it goes to the same place.
    fn once(&mut self, address: &Address, request: &Request, max_body: usize) -> Result<Response, String> {
        let kept = self.kept.take().filter(|link| link.address.is_same_place(address));
        // The server may have closed a connection that waited, and then only a request that changes nothing goes again.
        if let Some(mut link) = kept.filter(|_| request.method == "GET")
            && let Ok(answer) = link.ask(request, max_body)
        {
            self.keep(link, &answer);
            return Ok(answer);
        }
        let mut link = Link::open(address, &self.config, self.patience)?;
        let answer = link.ask(request, max_body).map_err(|error| format!("`{}`: {error}", address.host))?;
        self.keep(link, &answer);
        Ok(answer)
    }

    fn keep(&mut self, link: Link, answer: &Response) {
        let is_last = answer.header("connection").is_some_and(|value| value.eq_ignore_ascii_case("close"));
        let has_end = answer.header("content-length").is_some() || answer.header("transfer-encoding").is_some();
        self.kept = (has_end && !is_last).then_some(link);
    }
}
