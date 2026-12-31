//! The protocol over HTTP, for the programs of this machine: each request has its answer in one body, and there are no
//! sessions.

use std::collections::BTreeMap;
use std::io::{self, Read as _, Write as _};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rt_encoding_core::from_base64;
use rt_http_proto::http1::Request;
use rt_http_proto::server::{Conn, Incoming, Response, Settings};
use rt_json_core::{Value, parse, to_string};

use crate::server::{HEADER_MISMATCH, LEGACY, MODERN, Refusal, Reply, Server, VERSION};

/// Where the server is.
pub const PATH: &str = "/mcp";

const JSON: &str = "application/json";
/// The connections that are served at once; one more is closed.
const MAX_CONNECTIONS: usize = 64;

/// Whether an address is only of this machine.
#[must_use]
pub fn is_local(address: &SocketAddr) -> bool {
    address.ip().is_loopback()
}

/// Whether a `Host`, or what follows the scheme of an `Origin`, names this machine.
fn names_loopback(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or("", |(name, _)| name),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok_and(|address| address.is_loopback())
}

/// The value of a header.
fn header<'r>(request: &'r Request, name: &str) -> Option<&'r str> {
    let found = request.headers.iter().find(|(given, _)| given.eq_ignore_ascii_case(name));
    found.map(|(_, value)| value.trim())
}

fn problem(status: u16) -> Response {
    Response::problem(status)
}

/// The answer to a request.
#[must_use]
pub fn answer(server: &Server, request: &Request) -> Response {
    let is_web = |origin: &str| !origin.split_once("://").is_some_and(|(_, host)| names_loopback(host));
    if !header(request, "Host").is_some_and(names_loopback) || header(request, "Origin").is_some_and(is_web) {
        return problem(403);
    }
    if request.target.split('?').next() != Some(PATH) {
        return problem(404);
    }
    if request.method != "POST" {
        let mut refused = problem(405);
        refused.headers.push(("Allow".to_owned(), "POST".to_owned()));
        return refused;
    }
    let kind = header(request, "Content-Type").and_then(|kind| kind.split(';').next());
    if !kind.is_some_and(|kind| kind.trim().eq_ignore_ascii_case(JSON)) {
        return problem(415);
    }
    let reply = match mismatch(request) {
        Some((refusal, id)) => refusal.reply(id),
        None => server.reply(&request.body),
    };
    shown(&reply)
}

fn shown(reply: &Reply) -> Response {
    let Some(body) = &reply.body else {
        return Response { status: reply.status, headers: Vec::new(), body: Vec::new() };
    };
    match to_string(body) {
        Ok(body) => {
            let headers = vec![("Content-Type".to_owned(), JSON.to_owned())];
            Response { status: reply.status, headers, body: body.into_bytes() }
        }
        Err(_) => problem(500),
    }
}

/// What the headers say that the body does not, with the id of the request. A body that is no message is left to the
/// server, which says why.
fn mismatch(request: &Request) -> Option<(Refusal, Value)> {
    let body = parse(&request.body).ok()?;
    let id = body.get("id").cloned().unwrap_or(Value::Null);
    let refuse = |what: String| Some((Refusal::new(HEADER_MISMATCH, what).with_status(400), id.clone()));
    let given = header(request, "MCP-Protocol-Version");
    let params = body.get("params");
    let version = params.and_then(|params| params.get("_meta")).and_then(|meta| meta.get(VERSION));
    let Some(version) = version else {
        // A request without its revision in the body is of a session, and the header names that of the session.
        return match given {
            Some(MODERN) => {
                let message = format!("the body needs `{VERSION}` in `_meta`");
                let code = rt_lsp::message::ErrorCode::InvalidParams.number();
                body.get("id").and(Some((Refusal::new(code, message).with_status(400), id)))
            }
            Some(other) if !LEGACY.contains(&other) => {
                refuse(format!("this server has not the revision `{other}` of the protocol"))
            }
            _ => None,
        };
    };
    let method = body.get("method").and_then(Value::as_str);
    let name = match method {
        Some("tools/call" | "prompts/get") => params.and_then(|params| params.get("name")),
        Some("resources/read") => params.and_then(|params| params.get("uri")),
        _ => None,
    };
    let wanted = [
        ("MCP-Protocol-Version", version.as_str()),
        ("Mcp-Method", method),
        ("Mcp-Name", name.and_then(Value::as_str)),
    ];
    let wrong = wanted.into_iter().find(|(header_name, wanted)| {
        wanted.is_some_and(|wanted| header(request, header_name).and_then(plain).as_deref() != Some(wanted))
    });
    wrong.and_then(|(name, _)| refuse(format!("the header `{name}` is not what the body says")))
}

/// The value of a header, which is written `=?base64?…?=` when it is not plain ASCII.
fn plain(value: &str) -> Option<String> {
    match value.strip_prefix("=?base64?").and_then(|rest| rest.strip_suffix("?=")) {
        Some(coded) => String::from_utf8(from_base64(coded)?).ok(),
        None => Some(value.to_owned()),
    }
}

/// Serves the connections of a port, each in its thread, until the port fails.
///
/// # Errors
///
/// That of the port.
pub fn serve(listener: &TcpListener, server: &Server) -> io::Result<()> {
    let open = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        loop {
            let stream = match listener.accept() {
                Ok((stream, _)) => stream,
                // The client went away before it was served.
                Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => continue,
                Err(error) => return Err(error),
            };
            if open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                continue;
            }
            open.fetch_add(1, Ordering::Relaxed);
            let open = &open;
            scope.spawn(move || {
                // A connection that breaks is of its client, and the others go on.
                let _ = connection(stream, server);
                open.fetch_sub(1, Ordering::Relaxed);
            });
        }
    })
}

/// Serves a connection until it closes or nothing comes for too long.
fn connection(mut stream: TcpStream, server: &Server) -> io::Result<()> {
    let started = Instant::now();
    let now = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut conn = Conn::new(None, Settings::default(), now());
    let mut buffer = vec![0; 16 << 10];
    let mut taken = 0;
    loop {
        let mut waiting: BTreeMap<u32, Request> = BTreeMap::new();
        for incoming in conn.feed(&buffer[..taken], now()) {
            match incoming {
                Incoming::Request { id, request } => drop(waiting.insert(id, request)),
                Incoming::Cancelled { id } => drop(waiting.remove(&id)),
                // The connection itself refuses the bodies past the limit: its settings do not hold them.
                Incoming::Large { .. } | Incoming::Body { .. } => {}
            }
        }
        let any = !waiting.is_empty();
        for (id, request) in waiting {
            conn.respond(id, answer(server, &request));
        }
        conn.touch(now());
        loop {
            let output = conn.take_output();
            if output.is_empty() {
                break;
            }
            stream.write_all(&output)?;
        }
        if conn.is_closed() {
            return Ok(());
        }
        if any {
            // Requests that waited for these answers may be here already.
            taken = 0;
            continue;
        }
        let left = conn.deadline_ms().saturating_sub(now());
        if left == 0 {
            return Ok(());
        }
        stream.set_read_timeout(Some(Duration::from_millis(left)))?;
        taken = stream.read(&mut buffer)?;
        if taken == 0 {
            return Ok(());
        }
    }
}
