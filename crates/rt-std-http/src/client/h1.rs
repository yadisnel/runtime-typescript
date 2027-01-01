//! The requests of HTTP/1.1 (RFC 9112), one after the other on a connection.

use std::rc::Rc;

use rt_http_proto::http1::{self, HttpError, Limits, ResponseReader};
use rt_std_net::NetError;
use rt_std_net::link::Link;

use super::pool::Lease;
use super::proxy::Proxy;
use super::upload::{Place, Upload};
use super::{Again, Content, Failure, HOST, Head, Kind, MAX_CONNECT, Request, broken};

/// The body of an answer.
#[derive(Debug)]
pub(super) struct Body {
    /// What came and nobody took.
    ready: Vec<u8>,
    /// The connection and what reads it, until the end of the answer.
    rest: Option<(Lease, ResponseReader)>,
    /// The body of the request, when it goes in parts: the answer may end before.
    upload: Option<Rc<Upload>>,
}

/// A body with more bytes goes in pieces of so many, because each write takes a copy of its own.
const PIECE: usize = 256 << 10;

/// What goes of a request.
struct Encoded<'a> {
    /// Its start, and its body when it is short.
    start: Vec<u8>,
    /// The body that the program has whole and goes after.
    rest: &'a [u8],
    /// The length of a body that goes in parts, when it is known.
    length: Option<usize>,
}

fn encode<'a>(request: &'a Request, proxy: Option<&Proxy>) -> Result<Encoded<'a>, NetError> {
    let authority = request.authority();
    let target = if proxy.is_some() { format!("http://{authority}{}", request.path) } else { request.path.clone() };
    let mut out = http1::Request::new(&request.method, &target).header("Host", &request.host_field());
    if let Some(authorization) = proxy.and_then(|proxy| proxy.authorization.as_ref()) {
        out = out.header("Proxy-Authorization", authorization);
    }
    out.headers.extend(request.headers.iter().filter(|(name, _)| !name.eq_ignore_ascii_case(HOST)).cloned());
    match &request.body {
        Content::Whole(body) if body.len() > PIECE => {
            if !out.headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
                out = out.header("Content-Length", &body.len().to_string());
            }
            let (start, length) = out.encode_streamed().map_err(broken)?;
            if length != Some(body.len()) {
                return Err(broken("the length of the request is not that of its body"));
            }
            Ok(Encoded { start, rest: body, length: None })
        }
        Content::Whole(body) => {
            let start = out.body(body.to_vec()).encode().map_err(broken)?;
            Ok(Encoded { start, rest: &[], length: None })
        }
        Content::Parts(_) => {
            let (start, length) = out.encode_streamed().map_err(broken)?;
            Ok(Encoded { start, rest: &[], length })
        }
    }
}

/// Sends a request and reads the head of its answer.
pub(super) async fn send(lease: Lease, request: &Request, proxy: Option<&Proxy>) -> Result<(Head, Kind), Failure> {
    let Encoded { start, rest, length } = encode(request, proxy)?;
    // The whole body may be as large as the program wants, as it takes it by parts.
    let limits = Limits { max_body: usize::MAX, ..Limits::default() };
    let mut reader = ResponseReader::for_method(&request.method, limits);
    let link = lease.link()?.clone();
    // A server may answer and close before it reads the whole request, so its answer goes before this error.
    let mut written = link.write(start).await;
    for piece in rest.chunks(PIECE) {
        if written.is_err() {
            break;
        }
        written = link.write(piece.to_vec()).await;
    }
    let upload = match &request.body {
        Content::Whole(_) => None,
        Content::Parts(upload) => Some(Rc::clone(upload)),
    };
    if let Some(upload) = &upload {
        upload.goes_to(Place::Http1(link.clone()), length);
    }
    let mut has_answered = false;
    let (whole, is_whole) = loop {
        let data = match link.read().await {
            Ok(data) if data.is_empty() => Err(written.clone().err().unwrap_or_else(|| broken(HttpError::Truncated))),
            Err(error) => Err(written.clone().err().unwrap_or(error)),
            Ok(data) => Ok(data),
        };
        // A connection that another request had used may have ended before this one came.
        let again = if has_answered { Again::Never } else { Again::Idempotent };
        let data = data.map_err(|error| Failure { error, again })?;
        has_answered = true;
        if let Some(whole) = reader.feed(&data).map_err(broken)? {
            break (whole, true);
        }
        if let Some(partial) = reader.partial() {
            let body = std::mem::take(&mut partial.body);
            break (http1::Response { body, ..partial.clone() }, false);
        }
    };
    let mut body = Body { ready: whole.body, rest: Some((lease, reader)), upload };
    if is_whole {
        body.end().await;
    }
    let head = Head { status: whole.status, reason: whole.reason, headers: whole.headers };
    Ok((head, Kind::Http1(Box::new(body))))
}

impl Body {
    /// Leaves the connection for another request, or closes it when it serves no more.
    async fn end(&mut self) {
        if let Some((lease, reader)) = self.rest.take()
            && reader.keeps_alive()
            && self.upload.as_ref().is_none_or(|upload| upload.is_whole())
        {
            lease.give_back().await;
        }
    }

    pub(super) async fn next(&mut self) -> Result<Vec<u8>, NetError> {
        while self.ready.is_empty() {
            let Some((lease, reader)) = &mut self.rest else { break };
            let read = lease.link()?.read().await?;
            let ended = if read.is_empty() { reader.finish().map(Some) } else { reader.feed(&read) };
            match ended.map_err(broken)? {
                Some(whole) => {
                    self.ready = whole.body;
                    self.end().await;
                }
                None => {
                    if let Some(partial) = reader.partial() {
                        self.ready = std::mem::take(&mut partial.body);
                    }
                }
            }
        }
        Ok(std::mem::take(&mut self.ready))
    }
}

/// Asks a proxy for a tunnel to a server (RFC 9110, section 9.3.6).
pub(super) async fn open_tunnel(link: &Link, proxy: &Proxy, host: &str, port: u16) -> Result<(), NetError> {
    let mut request = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let Some(authorization) = &proxy.authorization {
        request.extend(["Proxy-Authorization: ", authorization, "\r\n"]);
    }
    request.push_str("\r\n");
    link.write(request.into_bytes()).await?;
    let mut reader = ResponseReader::new(Limits { max_body: MAX_CONNECT, ..Limits::default() });
    let status = loop {
        let data = link.read().await?;
        if data.is_empty() {
            return Err(refused("the proxy closed the connection"));
        }
        let whole = reader.feed(&data).map_err(broken)?.map(|whole| whole.status);
        if let Some(status) = whole.or_else(|| reader.partial().map(|partial| partial.status)) {
            break status;
        }
    };
    if (200..300).contains(&status) { Ok(()) } else { Err(refused(&format!("the proxy answered {status}"))) }
}

fn refused(what: &str) -> NetError {
    let code = "ERR_HTTP_PROXY";
    NetError { code, syscall: "connect", message: format!("connect {code}: {what}") }
}
