//! HTTP/1.1 messages of a server (RFC 9112): requests read from bytes that
//! arrive in any pieces, one after another on the same connection, with their body framed by
//! `Content-Length` or `Transfer-Encoding: chunked`, and responses written with their length.
//! What does not follow the grammar is refused with the status the server answers (`400`,
//! `413` for a body past its limit, `431` for fields past theirs, `501` for an unknown transfer
//! coding, `505` for another version).

use crate::chunked::Chunked;
use crate::early::Early;
use crate::fields::{
    self, Answer, CLOSE, CONNECTION, CONTENT_LENGTH, HEAD, TRANSFER_ENCODING, is_host, is_token,
    lists, parse_line, values,
};
use crate::http1::{CHUNKED, CRLF, HEAD_END, HttpError, Limits, MAX_FIELDS, Request};
use crate::input::Input;

/// Most bytes of a request's line and fields, by default.
pub const MAX_REQUEST_HEAD: usize = 64 << 10;
/// Most bytes of a request's body, by default.
pub const MAX_REQUEST_BODY: usize = 1 << 20;

/// The methods that change nothing in the server (RFC 9110, section 9.2.1).
pub(crate) const SAFE: [&str; 4] = ["GET", "HEAD", "OPTIONS", "TRACE"];
/// The option of a connection of HTTP/1.0 that stays open.
const KEEP_ALIVE: &str = "keep-alive";

/// The limits of a server's requests.
pub const SERVER_LIMITS: Limits =
    Limits { max_head: MAX_REQUEST_HEAD, max_body: MAX_REQUEST_BODY, max_fields: MAX_FIELDS };

/// Why a request was refused, with the status that answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The status of the answer.
    pub status: u16,
    /// What was wrong.
    pub reason: &'static str,
}

const FIELDS_TOO_LARGE: Refused = refused(431, "request header fields too large");
const CONTENT_TOO_LARGE: Refused = refused(413, "content too large");

const fn refused(status: u16, reason: &'static str) -> Refused {
    Refused { status, reason }
}

/// A request read, with whether the connection stays open after its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incoming {
    /// The request.
    pub request: Request,
    /// The request was HTTP/1.0.
    pub http10: bool,
    /// The connection stays open (RFC 9112, section 9.3).
    pub keep_alive: bool,
}

impl Incoming {
    /// The first field named `name`, ignoring case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        values(&self.request.headers, name).next()
    }
}

#[derive(Debug)]
enum State {
    Head,
    Body {
        incoming: Incoming,
        framing: Framing,
    },
    /// The body passes its limit or is of an early request, and the server has not said whether it takes it.
    Large {
        incoming: Incoming,
        framing: Framing,
    },
    Failed(Refused),
}

/// How the body of a request ends.
#[derive(Clone, Copy, Debug)]
enum Framing {
    /// Bytes that have not arrived.
    Length(usize),
    Chunked(Chunked),
}

/// Reads the requests of one connection.
#[derive(Debug)]
pub struct RequestReader {
    limits: Limits,
    input: Input,
    state: State,
    /// The client waits for a `100` before it sends the body, and nobody has asked yet.
    expecting: bool,
    /// Whether a body past its limit waits for the server to take it.
    holds_large: bool,
    /// The requests whose body waits too, whatever its length.
    early: Early,
    /// The most bytes of the body that is arriving, once the server has said it.
    allowed: Option<usize>,
    /// The bytes of that body that the server has taken.
    taken: usize,
}

impl Default for RequestReader {
    fn default() -> RequestReader {
        RequestReader::new(SERVER_LIMITS)
    }
}

impl RequestReader {
    /// A reader with `limits`.
    #[must_use]
    pub fn new(limits: Limits) -> RequestReader {
        RequestReader {
            limits,
            input: Input::default(),
            state: State::Head,
            expecting: false,
            holds_large: false,
            early: Early::default(),
            allowed: None,
            taken: 0,
        }
    }

    /// Makes a request whose body passes its limit wait for [`allow`](Self::allow) instead of failing.
    pub fn hold_large(&mut self) {
        self.holds_large = true;
    }

    /// Makes the body of the requests of `early` wait as a large one, in a reader that holds those.
    pub fn hold_early(&mut self, early: Early) {
        self.early = early;
    }

    /// The request that waits for [`allow`](Self::allow), without its body.
    #[must_use]
    pub fn large(&self) -> Option<Incoming> {
        let State::Large { incoming, .. } = &self.state else {
            return None;
        };
        let Request { method, target, headers, .. } = &incoming.request;
        let (method, target, headers) = (method.clone(), target.clone(), headers.clone());
        let request = Request { method, target, headers, body: Vec::new() };
        Some(Incoming { request, ..*incoming })
    }

    /// Takes up to `max_body` bytes of the body that waits; with more, the request is refused.
    pub fn allow(&mut self, max_body: usize) {
        self.state = match std::mem::replace(&mut self.state, State::Head) {
            State::Large { incoming, framing } => {
                let known = match framing {
                    Framing::Length(left) => left,
                    // The client writes the size of a chunk, which may be the largest number.
                    Framing::Chunked(chunks) => {
                        incoming.request.body.len().saturating_add(chunks.left())
                    }
                };
                self.allowed = Some(max_body);
                if known > max_body {
                    State::Failed(CONTENT_TOO_LARGE)
                } else {
                    State::Body { incoming, framing }
                }
            }
            other => other,
        };
    }

    /// How many bytes of the body that is arriving nobody has taken.
    pub(crate) fn arrived(&self) -> usize {
        if let State::Body { incoming, .. } = &self.state { incoming.request.body.len() } else { 0 }
    }

    /// Takes what has arrived of a body that the server has allowed.
    pub(crate) fn take_part(&mut self) -> Vec<u8> {
        let State::Body { incoming, .. } = &mut self.state else {
            return Vec::new();
        };
        let part = std::mem::take(&mut incoming.request.body);
        self.taken += part.len();
        part
    }

    /// Adds `bytes` to what has arrived.
    pub fn push(&mut self, bytes: &[u8]) {
        if !matches!(self.state, State::Failed(_)) {
            self.input.feed(bytes);
        }
    }

    /// Takes `bytes`; the next request once it is whole. Call [`RequestReader::next_request`] for the
    /// requests already buffered behind it.
    ///
    /// # Errors
    ///
    /// As [`RequestReader::next_request`].
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Option<Incoming>, Refused> {
        self.push(bytes);
        self.next_request()
    }

    /// The next request from what has arrived, if it is whole.
    ///
    /// # Errors
    ///
    /// [`Refused`], with the status of the answer, for a request that breaks the grammar or passes a
    /// limit; once it fails, every later call gives the same refusal.
    pub fn next_request(&mut self) -> Result<Option<Incoming>, Refused> {
        let r = self.advance();
        if let Err(e) = r {
            self.state = State::Failed(e);
        }
        r
    }

    /// Whether bytes of a request that has not ended are waiting (a connection that closes then
    /// cut it).
    #[must_use]
    pub fn is_partial(&self) -> bool {
        !self.input.rest().is_empty() || !matches!(self.state, State::Head)
    }

    /// The bytes that have arrived after the last request.
    pub(crate) fn rest(&self) -> &[u8] {
        self.input.rest()
    }

    /// Whether the fields of a request have begun to arrive and have not ended.
    #[must_use]
    pub fn in_head(&self) -> bool {
        matches!(self.state, State::Head) && !self.input.rest().is_empty()
    }

    /// Whether the next request has another method than those of [`SAFE`], as far as it has arrived.
    pub(crate) fn begins_unsafe(&self) -> bool {
        let mut line = self.input.rest();
        while let Some(rest) = line.strip_prefix(CRLF) {
            line = rest;
        }
        let may_be = |method: &&str| {
            let method = method.as_bytes();
            let is_it = |rest: &[u8]| rest.first().is_none_or(|&byte| byte == b' ');
            method.starts_with(line) || line.strip_prefix(method).is_some_and(is_it)
        };
        matches!(self.state, State::Head) && !SAFE.iter().any(may_be)
    }

    /// Whether the client waits for a `100 Continue` before it sends the body of the request that is
    /// arriving (RFC 9110, section 10.1.1). It is true once for each request.
    pub fn wants_continue(&mut self) -> bool {
        let State::Body { incoming, .. } = &self.state else {
            return false;
        };
        let begun = !incoming.request.body.is_empty() || !self.input.rest().is_empty();
        std::mem::take(&mut self.expecting) && !begun
    }

    fn advance(&mut self) -> Result<Option<Incoming>, Refused> {
        loop {
            match std::mem::replace(&mut self.state, State::Head) {
                State::Head => {
                    let Some(incoming) = self.head()? else {
                        return Ok(None);
                    };
                    let framing = body_framing(&incoming)?;
                    (self.allowed, self.taken) = (None, 0);
                    self.expecting = !incoming.http10
                        && lists(&incoming.request.headers, "expect", "100-continue");
                    let is_large =
                        matches!(framing, Framing::Length(n) if n > self.limits.max_body);
                    if is_large && !self.holds_large {
                        return Err(CONTENT_TOO_LARGE);
                    }
                    let is_early = self.holds_large
                        && !matches!(framing, Framing::Length(0))
                        && self.early.has(&incoming.request);
                    self.state = if is_large || is_early {
                        State::Large { incoming, framing }
                    } else {
                        State::Body { incoming, framing }
                    };
                }
                State::Body { mut incoming, mut framing } => {
                    let read = self.body(&mut incoming.request.body, &mut framing);
                    let may_grow = self.holds_large && self.allowed.is_none();
                    self.state = match read {
                        Ok(true) => return Ok(Some(incoming)),
                        Ok(false) => State::Body { incoming, framing },
                        Err(CONTENT_TOO_LARGE) if may_grow => State::Large { incoming, framing },
                        Err(refused) => return Err(refused),
                    };
                    return Ok(None);
                }
                large @ State::Large { .. } => {
                    self.state = large;
                    return Ok(None);
                }
                State::Failed(e) => return Err(e),
            }
        }
    }

    /// The line and fields of the next request, once they are whole.
    fn head(&mut self) -> Result<Option<Incoming>, Refused> {
        // Empty lines before a request line are ignored (RFC 9112, section 2.2).
        while self.input.rest().starts_with(CRLF) {
            self.input.take(CRLF.len());
        }
        let end = self.input.until(HEAD_END);
        if end.unwrap_or(self.input.rest().len()) > self.limits.max_head {
            return Err(FIELDS_TOO_LARGE);
        }
        end.map(|end| parse_request_head(self.input.take(end), self.limits)).transpose()
    }

    /// Takes what has arrived of a body; whether it is whole.
    fn body(&mut self, body: &mut Vec<u8>, framing: &mut Framing) -> Result<bool, Refused> {
        match framing {
            Framing::Length(left) => {
                let data = self.input.take(*left);
                body.extend_from_slice(data);
                *left -= data.len();
                Ok(*left == 0)
            }
            Framing::Chunked(chunks) => {
                let max_body = self.allowed.unwrap_or(self.limits.max_body) - self.taken;
                let limits = Limits { max_body, ..self.limits };
                chunks.read(&mut self.input, body, limits).map_err(|e| match e {
                    HttpError::TooLarge("body") => CONTENT_TOO_LARGE,
                    HttpError::TooLarge(_) => FIELDS_TOO_LARGE,
                    _ => refused(400, "malformed chunk"),
                })
            }
        }
    }
}

/// How the body of a request ends (RFC 9112, section 6.3): in chunks, by its length, or at once.
fn body_framing(incoming: &Incoming) -> Result<Framing, Refused> {
    let headers = &incoming.request.headers;
    let codings: Vec<&str> = values(headers, TRANSFER_ENCODING).flat_map(fields::members).collect();
    let mut lengths = values(headers, CONTENT_LENGTH);
    let length = lengths.next();
    let Some((last, others)) = codings.split_last() else {
        return match length.map_or(Some(0), fields::decimal) {
            None => Err(refused(400, "content length")),
            Some(_) if lengths.next().is_some() => Err(refused(400, "two content lengths")),
            Some(n) => Ok(Framing::Length(n)),
        };
    };
    let is_chunked = |coding: &&str| coding.eq_ignore_ascii_case(CHUNKED);
    if length.is_some() {
        Err(refused(400, "both a length and a transfer coding"))
    } else if incoming.http10 {
        Err(refused(400, "a transfer coding in HTTP/1.0"))
    } else if !is_chunked(last) || others.iter().any(is_chunked) {
        Err(refused(400, "chunked is not the last transfer coding"))
    } else if others.is_empty() {
        Ok(Framing::Chunked(Chunked::default()))
    } else {
        Err(refused(501, "transfer coding not implemented"))
    }
}

/// The method, target and version of a request line, `true` for HTTP/1.0.
fn parse_request_line(line: &str) -> Result<(&str, &str, bool), Refused> {
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(refused(400, "request line"));
    };
    if !is_token(method) {
        return Err(refused(400, "method"));
    }
    if target.is_empty() || !target.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(refused(400, "target"));
    }
    match version {
        "HTTP/1.1" => Ok((method, target, false)),
        "HTTP/1.0" => Ok((method, target, true)),
        v if v.starts_with("HTTP/") => Err(refused(505, "HTTP version not supported")),
        _ => Err(refused(400, "version")),
    }
}

/// The request line and fields of `head`, which ends in its empty line.
fn parse_request_head(head: &[u8], limits: Limits) -> Result<Incoming, Refused> {
    let text = fields::text_of_bytes(head);
    let mut lines = text.strip_suffix("\r\n\r\n").unwrap_or(&text).split("\r\n");
    let (method, target, http10) = parse_request_line(lines.next().unwrap_or_default())?;
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() == limits.max_fields {
            return Err(FIELDS_TOO_LARGE);
        }
        headers.push(parse_line(line).map_err(|reason| refused(400, reason))?);
    }
    // An HTTP/1.1 request has one `Host` (RFC 9112, section 3.2).
    let hosts: Vec<&str> = values(&headers, "host").collect();
    if (!http10 && hosts.is_empty()) || hosts.len() > 1 || !hosts.iter().all(|h| is_host(h)) {
        return Err(refused(400, "host"));
    }
    let keep_alive =
        !lists(&headers, CONNECTION, CLOSE) && (!http10 || lists(&headers, CONNECTION, KEEP_ALIVE));
    let request =
        Request { method: method.to_owned(), target: target.to_owned(), headers, body: Vec::new() };
    Ok(Incoming { request, http10, keep_alive })
}

/// The reason phrase of `status` (RFC 9110, section 15); empty for a status it does not name.
#[must_use]
pub fn reason_phrase(status: u16) -> &'static str {
    REASONS.iter().find(|(s, _)| *s == status).map_or("", |(_, reason)| reason)
}

/// The statuses of the HTTP Status Code Registry of IANA.
const REASONS: [(u16, &str); 60] = [
    (100, "Continue"),
    (101, "Switching Protocols"),
    (102, "Processing"),
    (103, "Early Hints"),
    (200, "OK"),
    (201, "Created"),
    (202, "Accepted"),
    (203, "Non-Authoritative Information"),
    (204, "No Content"),
    (205, "Reset Content"),
    (206, "Partial Content"),
    (207, "Multi-Status"),
    (208, "Already Reported"),
    (226, "IM Used"),
    (300, "Multiple Choices"),
    (301, "Moved Permanently"),
    (302, "Found"),
    (303, "See Other"),
    (304, "Not Modified"),
    (305, "Use Proxy"),
    (307, "Temporary Redirect"),
    (308, "Permanent Redirect"),
    (400, "Bad Request"),
    (401, "Unauthorized"),
    (402, "Payment Required"),
    (403, "Forbidden"),
    (404, "Not Found"),
    (405, "Method Not Allowed"),
    (406, "Not Acceptable"),
    (407, "Proxy Authentication Required"),
    (408, "Request Timeout"),
    (409, "Conflict"),
    (410, "Gone"),
    (411, "Length Required"),
    (412, "Precondition Failed"),
    (413, "Content Too Large"),
    (414, "URI Too Long"),
    (415, "Unsupported Media Type"),
    (416, "Range Not Satisfiable"),
    (417, "Expectation Failed"),
    (421, "Misdirected Request"),
    (422, "Unprocessable Content"),
    (423, "Locked"),
    (424, "Failed Dependency"),
    (425, "Too Early"),
    (426, "Upgrade Required"),
    (428, "Precondition Required"),
    (429, "Too Many Requests"),
    (431, "Request Header Fields Too Large"),
    (451, "Unavailable For Legal Reasons"),
    (500, "Internal Server Error"),
    (501, "Not Implemented"),
    (502, "Bad Gateway"),
    (503, "Service Unavailable"),
    (504, "Gateway Timeout"),
    (505, "HTTP Version Not Supported"),
    (506, "Variant Also Negotiates"),
    (507, "Insufficient Storage"),
    (508, "Loop Detected"),
    (511, "Network Authentication Required"),
];

/// The field with the protocols that a server offers, and the option of its connection.
const UPGRADE: &str = "upgrade";

/// What a server knows of the request it answers.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Asked {
    /// It was a `HEAD`.
    pub(crate) head: bool,
    /// It was HTTP/1.0.
    pub(crate) http10: bool,
    /// The connection closes after the answer.
    pub(crate) close: bool,
}

impl Asked {
    /// What the answer of `incoming` needs of it.
    pub(crate) fn of(incoming: &Incoming) -> Asked {
        Asked {
            head: incoming.request.method == HEAD,
            http10: incoming.http10,
            close: !incoming.keep_alive,
        }
    }
}

/// The status line and fields of `answer`; `chunked` when its body goes in chunks.
pub(crate) fn encode_head(answer: &Answer, asked: Asked, chunked: bool) -> Vec<u8> {
    let reason = answer.reason.as_deref().unwrap_or_else(|| reason_phrase(answer.status));
    let mut out = format!("HTTP/1.1 {} {reason}\r\n", answer.status);
    let connection = match asked {
        Asked { close: true, .. } => Some(CLOSE),
        Asked { http10: true, .. } => Some(KEEP_ALIVE),
        _ => None,
    };
    // Who offers another protocol says that the field is of this connection (RFC 9110, section 7.8).
    let upgrade = values(&answer.fields, UPGRADE).next().map(|_| UPGRADE);
    let options: Vec<&str> = connection.into_iter().chain(upgrade).collect();
    let options = options.join(", ");
    let own = [
        ("Connection", Some(options.as_str()).filter(|options| !options.is_empty())),
        ("Content-Length", answer.length.as_deref()),
        ("Transfer-Encoding", chunked.then_some(CHUNKED)),
    ];
    let own = own.iter().filter_map(|(name, value)| value.map(|value| (*name, value)));
    for (name, value) in answer.fields.iter().map(|(n, v)| (n.as_str(), v.as_str())).chain(own) {
        for part in [name, ": ", value, "\r\n"] {
            out.push_str(part);
        }
    }
    out.push_str("\r\n");
    fields::bytes_of_text(out)
}

/// The bytes of a response with status `status`, fields `headers` and `body`, framed by its
/// length, to a request of HTTP/1.1 other than `HEAD` on a connection that stays open. A `204` and a
/// `304` carry no body. Fields that are not valid are left out, and a status that is not from 200 to
/// 599 goes as 500.
#[must_use]
pub fn encode_response(status: u16, headers: &[(String, String)], body: &[u8]) -> Vec<u8> {
    let answer = Answer::new(status, headers, false, Some(body.len()));
    let mut out = encode_head(&answer, Asked::default(), false);
    if answer.has_body {
        out.extend_from_slice(body);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(bytes: &[u8]) -> Vec<Result<Incoming, Refused>> {
        let mut r = RequestReader::default();
        let mut out = Vec::new();
        let mut first = r.feed(bytes);
        loop {
            match first {
                Ok(Some(i)) => out.push(Ok(i)),
                Ok(None) => return out,
                Err(e) => {
                    out.push(Err(e));
                    return out;
                }
            }
            first = r.next_request();
        }
    }

    #[test]
    fn requests_follow_each_other_on_a_connection() {
        let bytes = b"\r\nGET /v1/databases HTTP/1.1\r\nHost: a\r\n\r\nPOST /x HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc";
        let got = read_all(bytes);
        assert_eq!(got.len(), 2);
        let first = got[0].as_ref().expect("first");
        assert_eq!(first.request.method, "GET");
        assert_eq!(first.request.target, "/v1/databases");
        assert!(first.keep_alive);
        assert_eq!(first.header("HOST"), Some("a"));
        let second = got[1].as_ref().expect("second");
        assert_eq!(second.request.body, b"abc");
        assert!(!second.keep_alive);
    }

    #[test]
    fn a_request_arrives_a_byte_at_a_time() {
        let bytes = b"PUT /d HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: chunked\r\n\r\n3;x=1\r\nabc\r\n2\r\nde\r\n0\r\nT: 1\r\n\r\n";
        let mut r = RequestReader::default();
        let mut got = None;
        for b in bytes {
            assert!(got.is_none());
            got = r.feed(std::slice::from_ref(b)).expect("valid");
            if got.is_none() {
                assert!(r.is_partial());
            }
        }
        let got = got.expect("whole");
        assert_eq!(got.request.body, b"abcde");
        assert!(!r.is_partial());
        assert_eq!(r.next_request(), Ok(None));
    }

    /// RFC 9112, 3.2 and 6.3: a target of visible characters, one `Host` (none needed in HTTP/1.0,
    /// never two) and a `Content-Length` of digits.
    #[test]
    fn targets_hosts_and_lengths_that_are_refused() {
        let status = |head: &[u8]| match read_all(head).remove(0) {
            Ok(_) => 200,
            Err(e) => e.status,
        };
        assert_eq!(status(b"GET  HTTP/1.1\r\nHost: h\r\n\r\n"), 400);
        assert_eq!(status(b"GET /\x01 HTTP/1.1\r\nHost: h\r\n\r\n"), 400);
        assert_eq!(status(b"GET / HTTP/1.0\r\nHost: a\r\nHost: b\r\n\r\n"), 400);
        assert_eq!(status(b"GET / HTTP/1.1\r\n\r\n"), 400);
        assert_eq!(status(b"POST / HTTP/1.1\r\nHost: h\r\nContent-Length: 1a\r\n\r\n"), 400);
        assert_eq!(status(b"POST / HTTP/1.1\r\nHost: h\r\nContent-Length:\r\n\r\n"), 400);
    }

    #[test]
    fn http10_closes_unless_it_asks_to_keep_alive() {
        let got = read_all(b"GET / HTTP/1.0\r\n\r\n");
        let first = got[0].as_ref().expect("valid");
        assert!(first.http10 && !first.keep_alive);
        let got = read_all(b"GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n");
        assert!(got[0].as_ref().expect("valid").keep_alive);
    }

    #[test]
    fn what_breaks_the_grammar_is_refused_with_its_status() {
        let cases: [(&[u8], u16); 16] = [
            (b"GET / HTTP/1.1\r\n\r\n", 400),
            (b"GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n", 400),
            (b"GET / HTTP/2.0\r\nHost: a\r\n\r\n", 505),
            (b"GET / FTP/1.1\r\nHost: a\r\n\r\n", 400),
            (b"GET  / HTTP/1.1\r\nHost: a\r\n\r\n", 400),
            (b"G(T / HTTP/1.1\r\nHost: a\r\n\r\n", 400),
            (b"GET /\x01 HTTP/1.1\r\nHost: a\r\n\r\n", 400),
            (b"GET / HTTP/1.1\nHost: a\r\n\r\n", 400),
            (b"GET / HTTP/1.1\r\nHost: a\r\n x\r\n\r\n", 400),
            (b"GET / HTTP/1.1\r\nHost a\r\n\r\n", 400),
            (b"GET / HTTP/1.1\r\nHost: a\x01\r\n\r\n", 400),
            (b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n", 400),
            (b"POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: gzip, chunked\r\n\r\n", 501),
            (b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1, 1\r\n\r\n", 400),
            (b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1048577\r\n\r\n", 413),
            (b"POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n", 400),
        ];
        for (bytes, status) in cases {
            let got = read_all(bytes);
            let last = got.last().expect("an answer");
            assert_eq!(
                last.as_ref().map_err(|e| e.status),
                Err(status),
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
        assert_eq!(
            read_all(b"GET / HTTP/1.1\r\nHost: \xff\r\n\r\n")[0].as_ref().map_err(|e| e.status),
            Err(400)
        );
    }

    #[test]
    fn limits_answer_413_and_431_and_the_reader_stays_refused() {
        let small = Limits { max_head: 64, max_body: 4, ..Limits::default() };
        let mut r = RequestReader::new(small);
        assert_eq!(r.feed(&[b'a'; 65]).map_err(|e| e.status), Err(431));
        assert_eq!(r.next_request().map_err(|e| e.status), Err(431));
        let mut r = RequestReader::new(small);
        let head =
            b"GET / HTTP/1.1\r\nHost: a\r\nX: 0123456789012345678901234567890123456789\r\n\r\n";
        assert_eq!(r.feed(head).map_err(|e| e.status), Err(431));
        let mut r = RequestReader::new(small);
        let chunked = b"POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n";
        assert_eq!(r.feed(chunked).map_err(|e| e.status), Err(413));
        let mut r = RequestReader::new(small);
        let open = b"POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n";
        assert_eq!(r.feed(open), Ok(None));
        assert_eq!(r.feed(&[b'1'; 70]).map_err(|e| e.status), Err(431));
        let mut r = RequestReader::new(small);
        assert_eq!(r.feed(b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 4\r\n\r\nab"), Ok(None));
        assert!(r.feed(b"cd").expect("valid").is_some());
    }

    #[test]
    fn responses_carry_their_length_and_only_valid_fields() {
        let headers = vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Content-Length".to_owned(), "99".to_owned()),
            ("Bad Name".to_owned(), "x".to_owned()),
            ("X-Bad".to_owned(), "a\r\nb".to_owned()),
        ];
        let out = encode_response(200, &headers, b"{}");
        assert_eq!(
            out,
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}"
        );
        assert_eq!(encode_response(204, &[], b"x"), b"HTTP/1.1 204 No Content\r\n\r\n");
        assert_eq!(encode_response(299, &[], b""), b"HTTP/1.1 299 \r\nContent-Length: 0\r\n\r\n");
        for s in [100, 201, 304, 401, 403, 404, 405, 406, 408, 409, 415, 422, 429, 500, 503, 504] {
            assert!(!reason_phrase(s).is_empty(), "{s}");
        }
    }
}
