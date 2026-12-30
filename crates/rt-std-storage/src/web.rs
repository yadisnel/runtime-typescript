//! What the requests of the crate share.

use std::time::{SystemTime, UNIX_EPOCH};

use rt_std_http::client::Body;
use rt_std_net::NetError;

/// The parts of a URL of HTTP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Url {
    pub is_tls: bool,
    /// With brackets when it is an IPv6 address.
    pub host: String,
    pub port: u16,
    /// With its query.
    pub path: String,
}

impl Url {
    /// Reads `scheme://host[:port][/path]`.
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let is_tls = match scheme {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let (host, path) = rest.find('/').map_or((rest, "/"), |at| rest.split_at(at));
        let (host, port) = match host.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
            _ => (host, if is_tls { 443 } else { 80 }),
        };
        (!host.is_empty()).then(|| Self { is_tls, host: host.to_owned(), port, path: path.to_owned() })
    }
}

/// The rest of a body, of which only the first `most` bytes and one more part are kept.
pub(crate) async fn read_all(body: &mut Body, most: usize) -> Result<Vec<u8>, NetError> {
    let mut all = Vec::new();
    while all.len() <= most {
        let part = body.next().await?;
        if part.is_empty() {
            break;
        }
        all.extend(part);
    }
    Ok(all)
}

/// The seconds since 1970.
pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}
