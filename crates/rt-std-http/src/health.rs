//! The paths where a balancer asks how the process is (D-037, 054 FR-012).

use std::net::IpAddr;

use rt_abi::lifecycle::Phase;
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::sender::Proxies;

/// The path that says whether the process takes requests, when the project does not move it.
pub const HEALTH_PATH: &str = "/_rt/health";
/// The path that says whether the process is alive, when the project does not move it.
pub const LIVE_PATH: &str = "/_rt/live";
/// What the manifest writes for a path that is off.
const OFF: &str = "false";
const OK: u16 = 200;
const FORBIDDEN: u16 = 403;
const NOT_ALLOWED: u16 = 405;
const UNAVAILABLE: u16 = 503;

/// The paths, and who may ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    /// `observability.health`, unless it is off.
    ready: Option<String>,
    /// `observability.live`, unless it is off.
    live: Option<String>,
    /// `observability.allow`; anybody without it.
    allowed: Option<Proxies>,
}

impl Default for Health {
    fn default() -> Self {
        Self::of(|_| None)
    }
}

impl Health {
    /// What `text` gives for the keys of `rt.toml`.
    pub fn of<'a>(text: impl Fn(&str) -> Option<&'a str>) -> Self {
        let path = |key, usual: &str| Some(text(key).unwrap_or(usual)).filter(|path| *path != OFF).map(str::to_owned);
        Self {
            ready: path("observability.health", HEALTH_PATH),
            live: path("observability.live", LIVE_PATH),
            allowed: text("observability.allow").map(Proxies::read),
        }
    }

    /// The answer to `request`, which `client` sent while the process was in `phase`; nothing when its path is of the
    /// program.
    #[must_use]
    pub fn answer(&self, request: &Request, client: IpAddr, phase: Phase) -> Option<Response> {
        let path = request.target.split('?').next();
        let (is_ready, is_live) = (self.ready.as_deref() == path, self.live.as_deref() == path);
        if !(is_ready || is_live) {
            return None;
        }
        if self.allowed.as_ref().is_some_and(|allowed| !allowed.has(client.to_canonical())) {
            return Some(Response::problem(FORBIDDEN));
        }
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return Some(said(NOT_ALLOWED, "GET and HEAD only", &[("Allow", "GET, HEAD")]));
        }
        Some(match phase {
            _ if is_live => said(OK, "alive", &[]),
            Phase::Ready => said(OK, "ready", &[]),
            Phase::Starting => said(UNAVAILABLE, "starting", &[]),
            Phase::Draining | Phase::Stopping => said(UNAVAILABLE, "stopping", &[]),
        })
    }
}

/// What a request gets while the process starts.
#[must_use]
pub fn starting() -> Response {
    let mut answer = Response::problem(UNAVAILABLE);
    answer.headers.push(("Retry-After".to_owned(), "1".to_owned()));
    answer
}

fn said(status: u16, text: &str, more: &[(&str, &str)]) -> Response {
    let usual = [("Content-Type", "text/plain; charset=utf-8"), ("Cache-Control", "no-store")];
    let headers = usual.iter().chain(more).map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    Response { status, headers, body: format!("{text}\n").into_bytes() }
}
