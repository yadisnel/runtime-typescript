//! `/_rt/health` and `/_rt/live` (053 FR-007, D-037), which the server answers without the program: one that is busy or
//! wrong is alive all the same.

use std::net::IpAddr;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::blocks::Blocks;
use crate::request_log::path_of;

/// How a setting says that a path is off.
const OFF: &str = "false";
const GET: &str = "GET";
const HEAD: &str = "HEAD";
const OK: u16 = 200;
const NOT_FOUND: u16 = 404;
const METHOD_NOT_ALLOWED: u16 = 405;
const UNAVAILABLE: u16 = 503;

/// The paths, and who may ask for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probes {
    health: Option<String>,
    live: Option<String>,
    /// The clients that get an answer; all of them without a list.
    allowed: Option<Blocks>,
}

impl Default for Probes {
    fn default() -> Self {
        Self::of(|_| None)
    }
}

impl Probes {
    /// What the keys `observability.*` of `rt.toml` set, whose values `text` gives.
    pub fn of<'t>(text: impl Fn(&str) -> Option<&'t str>) -> Self {
        let path = |key, usual: &str| Some(text(key).unwrap_or(usual)).filter(|path| *path != OFF).map(str::to_owned);
        Self {
            health: path("observability.health", "/_rt/health"),
            live: path("observability.live", "/_rt/live"),
            allowed: text("observability.allow").map(Blocks::read),
        }
    }

    /// The answer to `request` of `client`, when it asks for one of the paths. `is_ready` is false from the start of the
    /// shutdown on. A client that may not ask gets the answer of a path that is not there.
    #[must_use]
    pub fn answer(&self, request: &Request, client: IpAddr, is_ready: bool) -> Option<Response> {
        let path = Some(path_of(&request.target));
        let (status, body) = if path == self.health.as_deref() {
            if is_ready { (OK, "ready\n") } else { (UNAVAILABLE, "stopping\n") }
        } else if path == self.live.as_deref() {
            (OK, "live\n")
        } else {
            return None;
        };
        if self.allowed.as_ref().is_some_and(|allowed| !allowed.has(client)) {
            return Some(Response::problem(NOT_FOUND));
        }
        if ![GET, HEAD].contains(&request.method.as_str()) {
            let mut refused = Response::problem(METHOD_NOT_ALLOWED);
            refused.headers.push(("Allow".to_owned(), format!("{GET}, {HEAD}")));
            return Some(refused);
        }
        let headers = [("Content-Type", "text/plain; charset=utf-8"), ("Cache-Control", "no-store")];
        let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
        Some(Response { status, headers, body: body.into() })
    }
}
