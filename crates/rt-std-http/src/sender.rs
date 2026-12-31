//! Who sent a request (`trustProxy`): the address of its connection, or what the proxies that the project trusts say
//! of theirs in `X-Forwarded-*` and `Forwarded` (RFC 7239).

use std::net::{IpAddr, SocketAddr};

use rt_http_proto::http1::Request;

use crate::blocks::Blocks;

const FORWARDED: &str = "forwarded";
const FORWARDED_FOR: &str = "x-forwarded-for";
const FORWARDED_PROTO: &str = "x-forwarded-proto";
const FORWARDED_HOST: &str = "x-forwarded-host";
const SCHEMES: [&str; 2] = ["http", "https"];

/// The proxies that the project trusts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proxies(Blocks);

/// Who sent a request, and the URL that it wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// Its address.
    pub address: IpAddr,
    /// The scheme of the URL, when a proxy says it.
    pub scheme: Option<&'static str>,
    /// The host of the URL, when a proxy says it.
    pub host: Option<String>,
}

impl Client {
    /// The one at the other side of the connection.
    #[must_use]
    pub const fn direct(address: IpAddr) -> Self {
        Self { address, scheme: None, host: None }
    }
}

/// What one proxy says of the request that it got.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Hop {
    address: Option<IpAddr>,
    scheme: Option<&'static str>,
    host: Option<String>,
}

impl Proxies {
    /// The blocks of `text`, between commas. The manifest has checked them.
    #[must_use]
    pub fn read(text: &str) -> Self {
        Self(Blocks::read(text))
    }

    /// The proxies of the blocks `texts`.
    ///
    /// # Errors
    ///
    /// The text that is no block.
    pub fn of(texts: &[String]) -> Result<Self, &str> {
        Blocks::of(texts).map(Self)
    }

    /// Whether one of the blocks has `address`.
    #[must_use]
    pub fn has(&self, address: IpAddr) -> bool {
        self.0.has(address)
    }

    /// Who sent `request`, which came from `peer`. Each proxy adds what it saw at the end, so the lists are read from
    /// there, and the first address that is of no trusted proxy is the one of the client: what is before it, the client
    /// may have written.
    #[must_use]
    pub fn client(&self, peer: IpAddr, request: &Request) -> Client {
        let direct = Client::direct(peer.to_canonical());
        if !self.has(direct.address) {
            return direct;
        }
        let (old, new) = (old_hops(request), new_hops(request));
        if new.is_empty() {
            return with_last_values(request, self.walk(direct, &old).address);
        }
        let found = self.walk(direct.clone(), &new);
        // A proxy writes one of the two headers, and the other may be of the client: they must say the same.
        let is_right = old.is_empty() || self.walk(direct.clone(), &old).address == found.address;
        if is_right { found } else { direct }
    }

    /// The client that `hops` leads to from `direct`. A hop without a right address ends the way.
    fn walk(&self, direct: Client, hops: &[Hop]) -> Client {
        let mut found = direct;
        for hop in hops.iter().rev() {
            let Some(address) = hop.address.filter(|_| self.has(found.address)) else { break };
            found = Client { address, scheme: hop.scheme, host: hop.host.clone() };
        }
        found
    }
}

/// The client `address` with the scheme and the host of `X-Forwarded-Proto` and `X-Forwarded-Host`, of which the last value is the
/// one of the nearest proxy.
fn with_last_values(request: &Request, address: IpAddr) -> Client {
    let last = |name| values(request, name).last().map(str::trim);
    Client {
        address,
        scheme: last(FORWARDED_PROTO).and_then(known_scheme),
        host: last(FORWARDED_HOST).filter(|host| !host.is_empty()).map(str::to_owned),
    }
}

fn known_scheme(scheme: &str) -> Option<&'static str> {
    SCHEMES.into_iter().find(|known| known.eq_ignore_ascii_case(scheme))
}

/// The values between commas of all the headers `name`, in their order.
fn values<'r>(request: &'r Request, name: &'static str) -> impl Iterator<Item = &'r str> {
    let own = request.headers.iter().filter(move |(own, _)| own.eq_ignore_ascii_case(name));
    own.flat_map(|(_, value)| parts(value, ','))
}

/// The parts of `text` between the characters `mark` that are not inside quotes.
fn parts(text: &str, mark: char) -> Vec<&str> {
    let mut is_quoted = false;
    let is_mark = |c: char| {
        is_quoted ^= c == '"';
        c == mark && !is_quoted
    };
    text.split(is_mark).collect()
}

/// An address with a port or without: `192.0.2.1:80`, `[2001:db8::1]:80`, `2001:db8::1`.
fn address(text: &str) -> Option<IpAddr> {
    let text = text.trim();
    let bare = text.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')).unwrap_or(text);
    let found: Option<IpAddr> = bare.parse().ok();
    let found = found.or_else(|| text.parse().ok().map(|address: SocketAddr| address.ip()));
    found.map(|address| address.to_canonical())
}

/// What `X-Forwarded-For` says.
fn old_hops(request: &Request) -> Vec<Hop> {
    values(request, FORWARDED_FOR).map(|value| Hop { address: address(value), ..Hop::default() }).collect()
}

/// What `Forwarded` says: `for=192.0.2.1;proto=https;host="a.test:80"` for each proxy.
fn new_hops(request: &Request) -> Vec<Hop> {
    values(request, FORWARDED).map(hop).collect()
}

fn hop(element: &str) -> Hop {
    let pairs = parts(element, ';').into_iter().filter_map(|pair| pair.split_once('='));
    pairs.fold(Hop::default(), |hop, (name, value)| {
        let value = value.trim().trim_matches('"');
        match name.trim().to_ascii_lowercase().as_str() {
            "for" => Hop { address: address(value), ..hop },
            "proto" => Hop { scheme: known_scheme(value), ..hop },
            "host" => Hop { host: Some(value.to_owned()).filter(|host| !host.is_empty()), ..hop },
            _ => hop,
        }
    })
}
