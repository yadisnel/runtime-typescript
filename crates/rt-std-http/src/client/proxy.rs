//! The proxy of each request (034 FR-006), from `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY`.

use std::fmt;
use std::net::IpAddr;

use rt_std_encoding::base64;

use super::policy::Block;

const HTTP_PORT: u16 = 80;
const HTTPS_PORT: u16 = 443;

/// A proxy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proxy {
    /// Its name or its address, this one without brackets.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// Whether the client speaks TLS with it.
    pub is_tls: bool,
    /// The value of `Proxy-Authorization`, when its URL has a user.
    pub authorization: Option<String>,
}

/// A text that is no URL of a proxy. It does not say the text, which may have a password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAProxy;

impl fmt::Display for NotAProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the URL of the proxy is not `http://host:port` or `https://host:port`")
    }
}

impl std::error::Error for NotAProxy {}

/// A text with its `%41` as characters.
fn decoded(text: &str) -> Result<Vec<u8>, NotAProxy> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        if *first != b'%' {
            out.push(*first);
            continue;
        }
        let digit = |at: usize| after.get(at).and_then(|digit| char::from(*digit).to_digit(16));
        let (Some(high), Some(low)) = (digit(0), digit(1)) else { return Err(NotAProxy) };
        out.push(u8::try_from(high * 16 + low).map_err(|_| NotAProxy)?);
        rest = &after[2..];
    }
    Ok(out)
}

/// The host without brackets, and the port when there is one.
fn host_and_port(text: &str) -> Option<(&str, Option<u16>)> {
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (host, rest) = rest.split_once(']')?;
        host.parse::<IpAddr>().ok().filter(IpAddr::is_ipv6)?;
        (host, if rest.is_empty() { None } else { Some(rest.strip_prefix(':')?) })
    } else {
        text.split_once(':').map_or((text, None), |(host, port)| (host, Some(port)))
    };
    let is_host = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:".contains(&b));
    let port =
        port.map(|port| port.parse().ok().filter(|port| *port != 0)).map_or(Some(None), |port| port.map(Some))?;
    is_host.then_some((host, port))
}

impl Proxy {
    /// Reads `http://user:password@host:port`. Without a scheme it is of HTTP, as in curl.
    ///
    /// # Errors
    ///
    /// [`NotAProxy`].
    pub fn parse(text: &str) -> Result<Self, NotAProxy> {
        let (scheme, rest) = text.split_once("://").unwrap_or(("http", text));
        let is_tls = match scheme.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err(NotAProxy),
        };
        let (login, place) = rest.rsplit_once('@').map_or((None, rest), |(login, place)| (Some(login), place));
        let place = place.strip_suffix('/').unwrap_or(place);
        let (host, port) = host_and_port(place).ok_or(NotAProxy)?;
        let authorization = login.map(|login| {
            let (user, password) = login.split_once(':').unwrap_or((login, ""));
            let pair = [decoded(user)?, b":".to_vec(), decoded(password)?].concat();
            Ok(format!("Basic {}", String::from_utf8_lossy(&base64::encode(&pair, false, true))))
        });
        let port = port.unwrap_or(if is_tls { HTTPS_PORT } else { HTTP_PORT });
        Ok(Self { host: host.to_owned(), port, is_tls, authorization: authorization.transpose()? })
    }
}

/// What does not go through a proxy.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Direct {
    All,
    Block(Block),
    /// A domain with the names under it, or only those when it was written with a dot before it, and its port if any.
    Domain {
        name: String,
        only_under: bool,
        port: Option<u16>,
    },
}

impl Direct {
    fn parse(text: &str) -> Option<Self> {
        if text == "*" {
            return Some(Self::All);
        }
        if let Ok(block) = text.parse() {
            return Some(Self::Block(block));
        }
        let (host, port) = host_and_port(text)?;
        if let Ok(address) = host.parse::<IpAddr>() {
            return Some(Self::Domain { name: address.to_string(), only_under: false, port });
        }
        let name = host.strip_prefix('.').unwrap_or(host);
        Some(Self::Domain { name: name.to_ascii_lowercase(), only_under: name.len() < host.len(), port })
    }

    fn has(&self, host: &str, address: Option<IpAddr>, port: u16) -> bool {
        match self {
            Self::All => true,
            Self::Block(block) => address.is_some_and(|address| block.has(address)),
            Self::Domain { name, only_under, port: only } => {
                let is_under = || address.is_none() && host.strip_suffix(name).is_some_and(|rest| rest.ends_with('.'));
                only.is_none_or(|only| only == port) && ((!only_under && host == name) || is_under())
            }
        }
    }
}

/// The proxies of a client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proxies {
    http: Option<Proxy>,
    https: Option<Proxy>,
    direct: Vec<Direct>,
}

impl Proxies {
    /// One proxy for every request.
    #[must_use]
    pub fn only(proxy: Proxy) -> Self {
        Self { http: Some(proxy.clone()), https: Some(proxy), direct: Vec::new() }
    }

    /// The ones that the environment says. Each variable may be in lower case, which goes first, or in upper case.
    ///
    /// # Errors
    ///
    /// [`NotAProxy`] when `HTTP_PROXY` or `HTTPS_PROXY` cannot be read. What cannot be read of `NO_PROXY` is passed over, as
    /// its forms are not the same in every program.
    pub fn from_environment(read: impl Fn(&str) -> Option<String>) -> Result<Self, NotAProxy> {
        let value = |name: &str| {
            let given = |name: &str| read(name).filter(|value| !value.is_empty());
            given(name).or_else(|| given(&name.to_ascii_uppercase()))
        };
        let proxy = |name| value(name).map(|text| Proxy::parse(&text)).transpose();
        let direct = value("no_proxy").unwrap_or_default();
        let direct = direct.split([',', ' ']).filter_map(|text| Direct::parse(text.trim())).collect();
        Ok(Self { http: proxy("http_proxy")?, https: proxy("https_proxy")?, direct })
    }

    /// The proxy of a request, or none when the client connects by itself. This machine never needs one.
    #[must_use]
    pub fn of(&self, is_tls: bool, host: &str, port: u16) -> Option<&Proxy> {
        let bare = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host).to_ascii_lowercase();
        let bare = bare.strip_suffix('.').unwrap_or(&bare);
        let address: Option<IpAddr> = bare.parse().ok();
        let is_here = bare == "localhost" || address.is_some_and(|address| address.to_canonical().is_loopback());
        if is_here || self.direct.iter().any(|direct| direct.has(bare, address, port)) {
            return None;
        }
        if is_tls { self.https.as_ref() } else { self.http.as_ref() }
    }
}
