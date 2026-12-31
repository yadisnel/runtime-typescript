//! The paths where a balancer asks how the process is, and those of its metrics, its profile, its jobs and its settings.

use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::time::Duration;

use rt_abi::lifecycle::Phase;
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::blocks::Blocks;

/// The path that says whether the process takes requests, when the project does not move it.
pub const HEALTH_PATH: &str = "/_rt/health";
/// The path that says whether the process is alive, when the project does not move it.
pub const LIVE_PATH: &str = "/_rt/live";
/// The path of the metrics, when the project does not move it.
pub const METRICS_PATH: &str = "/_rt/metrics";
/// The path of what the cores do with their CPU, in a program with `observability.profiling`.
pub const PROFILE_PATH: &str = "/_rt/debug/profile";
/// That of what the heaps of the cores hold, in the same programs.
pub const HEAP_PATH: &str = "/_rt/debug/heap";
/// The path of the list of the server functions, which the program answers to the clients that may ask.
pub const FUNCTIONS_PATH: &str = "/_rt/fn";
/// The path of the scheduled jobs of the program.
pub const JOBS_PATH: &str = "/_rt/jobs";
/// The path of the settings of a program with `observability.config`.
pub const CONFIG_PATH: &str = "/_rt/config";
/// The seconds that a profile may take, and those of one that does not say them.
const PROFILE_SECONDS: RangeInclusive<u64> = 1..=300;
const USUAL_SECONDS: u64 = 30;
/// The method of the request that the program gets for its metrics. No client can send it, since it is no token of HTTP.
pub const SCRAPE: &str = ":metrics";
/// That of the request that it gets for its jobs.
pub const JOBS: &str = ":jobs";
/// That of the request that it gets for its settings.
pub const CONFIG: &str = ":config";
/// What the manifest writes for a path that is off.
const OFF: &str = "false";
const ON: &str = "true";
const OK: u16 = 200;
const WRONG: u16 = 400;
const FORBIDDEN: u16 = 403;
const NOT_ALLOWED: u16 = 405;
const CONFLICT: u16 = 409;
const UNAVAILABLE: u16 = 503;

/// What a request for one of the paths gets.
#[derive(Debug, PartialEq)]
pub enum Told {
    /// This answer.
    Answer(Response),
    /// The metrics, which the program has.
    Metrics,
    /// The scheduled jobs, which the program has too.
    Jobs,
    /// The settings of the program.
    Config,
    /// What the cores do with their CPU during this time.
    Profile(Duration),
    /// What the heaps of the cores hold.
    Heap,
}

impl Told {
    /// The method of the request that the program gets for it, when the program is the one that answers.
    #[must_use]
    pub fn method(&self) -> Option<&'static str> {
        match self {
            Self::Metrics => Some(SCRAPE),
            Self::Jobs => Some(JOBS),
            Self::Config => Some(CONFIG),
            Self::Answer(_) | Self::Profile(_) | Self::Heap => None,
        }
    }
}

/// Why there is no profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoProfile {
    /// Another one is being taken.
    Another,
    /// The kernel does not give the samples, for this reason.
    Refused(String),
}

/// The paths, and who may ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    /// `observability.health`, unless it is off.
    ready: Option<String>,
    /// `observability.live`, unless it is off.
    live: Option<String>,
    /// `observability.metrics`, unless it is off.
    metrics: Option<String>,
    /// The path of the server functions, under `routing.base_path`.
    functions: String,
    /// `observability.profiling`.
    profiles: bool,
    /// `observability.config`.
    settings: bool,
    /// `observability.allow`; anybody without it.
    allowed: Option<Blocks>,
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
            metrics: path("observability.metrics", METRICS_PATH),
            functions: text("routing.base_path").unwrap_or_default().trim_end_matches('/').to_owned() + FUNCTIONS_PATH,
            profiles: text("observability.profiling") == Some(ON),
            settings: text("observability.config") == Some(ON),
            allowed: text("observability.allow").map(Blocks::read),
        }
    }

    /// What there is at `path` that does not depend on the request.
    fn kept(&self, path: &str) -> Option<Told> {
        match path {
            _ if self.metrics.as_deref() == Some(path) => Some(Told::Metrics),
            JOBS_PATH => Some(Told::Jobs),
            CONFIG_PATH if self.settings => Some(Told::Config),
            HEAP_PATH if self.profiles => Some(Told::Heap),
            _ => None,
        }
    }

    /// What `request` gets, which `client` sent while the process was in `phase`; nothing when its path is of the
    /// program.
    #[must_use]
    pub fn answer(&self, request: &Request, client: IpAddr, phase: Phase) -> Option<Told> {
        let (path, query) = request.target.split_once('?').unwrap_or((&request.target, ""));
        let is_profile = self.profiles && path == PROFILE_PATH;
        let kept = self.kept(path);
        let path = Some(path);
        let (is_ready, is_live) = (self.ready.as_deref() == path, self.live.as_deref() == path);
        let is_list = path == Some(&*self.functions);
        if !(is_ready || is_live || is_profile || is_list || kept.is_some()) {
            return None;
        }
        if self.allowed.as_ref().is_some_and(|allowed| !allowed.has(client.to_canonical())) {
            return Some(Told::Answer(Response::problem(FORBIDDEN)));
        }
        if is_list {
            return None;
        }
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return Some(Told::Answer(said(NOT_ALLOWED, "GET and HEAD only", &[("Allow", "GET, HEAD")])));
        }
        if kept.is_some() {
            return kept;
        }
        if is_profile {
            return Some(seconds_of(query).map_or_else(
                || Told::Answer(said(WRONG, "seconds goes from 1 to 300", &[])),
                |seconds| Told::Profile(Duration::from_secs(seconds)),
            ));
        }
        Some(Told::Answer(match phase {
            _ if is_live => said(OK, "alive", &[]),
            Phase::Ready => said(OK, "ready", &[]),
            Phase::Starting => said(UNAVAILABLE, "starting", &[]),
            Phase::Draining | Phase::Stopping => said(UNAVAILABLE, "stopping", &[]),
        }))
    }

    /// Whether `target`, which the program would answer after the rules of the project, is the list of the functions and
    /// `client` may not ask for it.
    #[must_use]
    pub fn hides(&self, target: &str, client: IpAddr) -> bool {
        let is_list = target.split('?').next() == Some(FUNCTIONS_PATH);
        is_list && self.allowed.as_ref().is_some_and(|allowed| !allowed.has(client.to_canonical()))
    }
}

/// Whether `method` is that of a request of the server itself.
#[must_use]
pub fn is_own(method: &str) -> bool {
    [SCRAPE, JOBS, CONFIG].contains(&method)
}

/// The seconds that the query of a profile asks for.
fn seconds_of(query: &str) -> Option<u64> {
    match query.split('&').find_map(|part| part.strip_prefix("seconds=")) {
        Some(text) => text.parse().ok().filter(|seconds| PROFILE_SECONDS.contains(seconds)),
        None => Some(USUAL_SECONDS),
    }
}

/// The answer with a profile, or with why there is none.
#[must_use]
pub fn profiled(profile: Result<Vec<u8>, NoProfile>) -> Response {
    match profile {
        Ok(body) => {
            let headers = [
                ("Content-Type", "application/octet-stream"),
                ("Content-Disposition", "attachment; filename=\"cpu.pb.gz\""),
                ("Cache-Control", "no-store"),
            ];
            let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
            Response { status: OK, headers, body }
        }
        Err(NoProfile::Another) => said(CONFLICT, "another profile is being taken", &[]),
        Err(NoProfile::Refused(reason)) => said(UNAVAILABLE, &reason, &[]),
    }
}

/// The answer with what the heaps hold, in JSON.
#[must_use]
pub fn counted(body: Vec<u8>) -> Response {
    let headers = [("Content-Type", "application/json"), ("Cache-Control", "no-store")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
    Response { status: OK, headers, body }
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
