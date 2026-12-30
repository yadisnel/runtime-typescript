//! What a development build answers on its own for `rt dev` (041): the client of the browser, which goes in every page,
//! and the WebSocket that tells it what `rt dev` does. The program only passes the bytes of the WebSocket on.

use std::net::IpAddr;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::ws::handshake::{self, Refused};

/// The path of the WebSocket.
pub const SOCKET_PATH: &str = "/_rt/dev/ws";
/// The path of the client.
pub const CLIENT_PATH: &str = "/_rt/dev/client.js";
/// The variable with the path of the socket where `rt dev` answers.
pub const SOCKET_VARIABLE: &str = "RT_DEV_SOCKET";
/// The variable with the number of the build.
pub const BUILD_VARIABLE: &str = "RT_DEV_BUILD";
/// The variable with the address that `rt dev` was asked to listen on.
pub const HOST_VARIABLE: &str = "RT_DEV_HOST";
/// The variable with the path of the socket where the process that serves hands its listeners over.
pub const HANDOVER_VARIABLE: &str = "RT_DEV_HANDOVER";
/// The first line of the connection to `rt dev` that lives as long as the program.
pub const CONTROL_LINE: &str = "control\n";
/// The first line of a connection to `rt dev` that carries a WebSocket of the browser.
pub const SOCKET_LINE: &str = "socket\n";

/// The milliseconds that the connections of the program have to finish when the next build serves (041 FR-004).
pub const DRAIN_MS: u64 = 5_000;

const CLIENT: &str = include_str!("client.js");
const HTML: &str = "text/html";
const BODY_END: &[u8] = b"</body>";
const TEMPORARY_REDIRECT: u16 = 307;
const FORBIDDEN: u16 = 403;
const BAD_REQUEST: u16 = 400;
const UPGRADE_REQUIRED: u16 = 426;

/// What the program knows of the `rt dev` that started it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dev {
    /// The path of the socket where `rt dev` answers.
    pub socket: String,
    /// The number of the build.
    pub build: u32,
    /// Whether the endpoints answer to other machines too.
    pub is_open: bool,
}

/// What a request to the paths of development gets.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// This one.
    Whole(Response),
    /// A WebSocket, with these fields of its `101`.
    Socket(Vec<(String, String)>),
}

impl Dev {
    /// What the variables of the environment say; nothing when `rt dev` did not start the program.
    #[must_use]
    pub fn of(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let given = |name| variable(name).filter(|value| !value.is_empty());
        Some(Self {
            socket: given(SOCKET_VARIABLE)?,
            build: given(BUILD_VARIABLE)?.parse().ok()?,
            is_open: given(HOST_VARIABLE).is_some(),
        })
    }

    /// The answer to `request`, which came from `peer`; nothing when its path is of the program.
    #[must_use]
    pub fn answer(&self, request: &Request, peer: IpAddr) -> Option<Answer> {
        let path = request.target.split('?').next().unwrap_or_default();
        if path != SOCKET_PATH && path != CLIENT_PATH {
            return None;
        }
        let host = field(&request.headers, "host").unwrap_or_default();
        if !(self.is_open || peer.to_canonical().is_loopback() && is_local(host)) {
            return Some(Answer::Whole(Response::problem(FORBIDDEN)));
        }
        Some(if path == CLIENT_PATH { Answer::Whole(client()) } else { socket(request) })
    }

    /// The answer to a `request` of a browser that comes when another process serves, on a connection that was open before:
    /// to ask again, on a new connection. This process would give a page of the build before, which would load twice.
    /// Nothing for any other client, whose request this process answers.
    #[must_use]
    pub fn moved(request: &Request) -> Option<Answer> {
        let has = |name| field(&request.headers, name).is_some();
        let asks_for_page = || field(&request.headers, "accept").is_some_and(|kinds| kinds.contains(HTML));
        // A target that starts with two bars would lead to another site.
        let is_path = request.target.starts_with('/') && !request.target.starts_with("//");
        let goes = is_path
            && ["GET", "HEAD"].contains(&&*request.method)
            && !has("upgrade")
            && (has("sec-fetch-mode") || asks_for_page());
        let headers = [("Location", &*request.target), ("Cache-Control", "no-store")];
        let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
        goes.then(|| Answer::Whole(Response { status: TEMPORARY_REDIRECT, headers, body: Vec::new() }))
    }

    /// `answer` with the client, when it is a page.
    #[must_use]
    pub fn with_client(&self, mut answer: Response) -> Response {
        if answer.body.is_empty() {
            return answer;
        }
        if let Some(script) = self.script(&mut answer.headers) {
            let at = body_end(&answer.body);
            answer.body.splice(at..at, script);
        }
        answer
    }

    /// The element that loads the client in the answer with `headers`, when it is a page. The fields that tell the bytes
    /// of the page go, for it has others.
    #[must_use]
    pub fn script(&self, headers: &mut Vec<(String, String)>) -> Option<Vec<u8>> {
        let has_client =
            field(headers, "content-encoding").is_none() && field(headers, "content-type").is_some_and(is_page);
        if !has_client {
            return None;
        }
        let policy = field(headers, "content-security-policy").and_then(nonce);
        let nonce = policy.map(|nonce| format!(" nonce=\"{nonce}\"")).unwrap_or_default();
        let script = format!("<script{nonce} src=\"{CLIENT_PATH}?build={}\"></script>", self.build);
        // The length is written with the answer, and a hash of the page is no longer its own.
        headers.retain(|(name, _)| !["content-length", "etag"].iter().any(|told| name.eq_ignore_ascii_case(told)));
        Some(script.into_bytes())
    }
}

/// The value of the first field `name`.
fn field<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    fields.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

/// Whether `host`, with its port, names this machine. Another name that leads here may be of a site that wants to read
/// what only this machine should.
fn is_local(host: &str) -> bool {
    let name = match host.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        Some((address, _)) => address,
        None => host.split(':').next().unwrap_or_default(),
    };
    let name = name.to_ascii_lowercase();
    name == "localhost"
        || name.ends_with(".localhost")
        || name.parse::<IpAddr>().is_ok_and(|address| address.to_canonical().is_loopback())
}

fn is_page(kind: &str) -> bool {
    kind.split(';').next().is_some_and(|kind| kind.trim().eq_ignore_ascii_case(HTML))
}

/// The nonce of a policy, when it has a right one (CSP Level 3, section 2.3.1).
fn nonce(policy: &str) -> Option<&str> {
    let nonce = policy.split_once("'nonce-")?.1.split_once('\'')?.0;
    let is_right = !nonce.is_empty() && nonce.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/-_=".contains(&b));
    is_right.then_some(nonce)
}

/// Where the last `</body>` of a page is, or its end.
fn body_end(page: &[u8]) -> usize {
    page.windows(BODY_END.len()).rposition(|part| part.eq_ignore_ascii_case(BODY_END)).unwrap_or(page.len())
}

fn client() -> Response {
    let headers = [("Content-Type", "text/javascript; charset=utf-8"), ("Cache-Control", "no-store")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
    Response { status: 200, headers, body: CLIENT.as_bytes().to_vec() }
}

fn socket(request: &Request) -> Answer {
    let refuse = |status, headers: &[(&str, &str)]| {
        let mut answer = Response::problem(status);
        answer.headers.extend(headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
        Answer::Whole(answer)
    };
    let agreed = match handshake::accept(&request.method, &request.headers, &[], false) {
        Ok((fields, _)) => fields,
        Err(Refused::NotAnUpgrade) => return refuse(UPGRADE_REQUIRED, &[("Upgrade", "websocket")]),
        Err(Refused::Version) => return refuse(UPGRADE_REQUIRED, &[("Sec-WebSocket-Version", "13")]),
        Err(Refused::Request(_) | Refused::Answer(_)) => return refuse(BAD_REQUEST, &[]),
    };
    // Any site can open a WebSocket to this machine, and only its `Origin` tells.
    let host = field(&request.headers, "host").unwrap_or_default();
    let origin = field(&request.headers, "origin").and_then(|origin| origin.split_once("://")).map(|(_, host)| host);
    if origin.is_none_or(|origin| !origin.eq_ignore_ascii_case(host)) {
        return refuse(FORBIDDEN, &[]);
    }
    Answer::Socket(agreed)
}
