//! HTTP/1.1 messages of a client (RFC 9112): a request written with its framing, and a response
//! read from bytes that arrive in any pieces, with its body framed by `Content-Length`, by
//! `Transfer-Encoding: chunked` or by the end of the connection (RFC 9112, section 6.3). Interim
//! responses (1xx) are skipped, except 101, which ends HTTP on its connection. Whatever does not follow the grammar, or passes the limits, is
//! refused: bare newlines, folded fields, two lengths, a length with chunks, other transfer
//! codings.

use std::fmt;
use std::fmt::Write as _;

use crate::chunked::Chunked;
use crate::fields::{
    self, CLOSE, CONNECTION, CONTENT_LENGTH, HEAD, TRANSFER_ENCODING, is_field_value, is_host,
    is_token, parse_line, values,
};
use crate::input::Input;

/// Most bytes of a status line and its fields, by default.
pub const MAX_HEAD: usize = 64 << 10;
/// Most bytes of a body, by default.
pub const MAX_BODY: usize = 16 << 20;
/// Most fields of a message, by default.
pub const MAX_FIELDS: usize = 100;

pub(crate) const CRLF: &[u8] = b"\r\n";
/// The status after which the connection speaks another protocol.
const SWITCHING_PROTOCOLS: u16 = 101;
const VERSION: &str = "HTTP/1.1";
/// The version of an HTTP/1.0 answer.
const VERSION_1_0: &str = "HTTP/1.0";
/// The end of the fields of a message.
pub(crate) const HEAD_END: &[u8] = b"\r\n\r\n";
pub(crate) const CHUNKED: &str = "chunked";

/// Why a message was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpError {
    /// The response does not follow the grammar.
    Malformed(&'static str),
    /// The response passes a limit.
    TooLarge(&'static str),
    /// The connection closed before the response ended.
    Truncated,
    /// The request cannot be written.
    BadRequest(&'static str),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::Malformed(what) => write!(f, "malformed HTTP response: {what}"),
            HttpError::TooLarge(what) => write!(f, "HTTP response too large: {what}"),
            HttpError::Truncated => {
                f.write_str("the connection closed before the HTTP response ended")
            }
            HttpError::BadRequest(what) => write!(f, "HTTP request not valid: {what}"),
        }
    }
}

impl std::error::Error for HttpError {}

/// A request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Method.
    pub method: String,
    /// Target (origin form: path and query).
    pub target: String,
    /// Fields, in order.
    pub headers: Vec<(String, String)>,
    /// Body.
    pub body: Vec<u8>,
}

impl Request {
    /// A request without fields or body.
    #[must_use]
    pub fn new(method: &str, target: &str) -> Request {
        Request {
            method: method.to_owned(),
            target: target.to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// The request with field `name: value` added.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Request {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// The request with `body`.
    #[must_use]
    pub fn body(mut self, body: Vec<u8>) -> Request {
        self.body = body;
        self
    }

    /// The bytes of the request, with `Content-Length` when it has a body or its method gives a
    /// meaning to one (RFC 9110, section 8.6).
    ///
    /// # Errors
    ///
    /// [`HttpError::BadRequest`] for a method, target or field that cannot be written.
    pub fn encode(&self) -> Result<Vec<u8>, HttpError> {
        let given = self.check()?;
        if given.is_some_and(|length| length != self.body.len()) {
            return Err(HttpError::BadRequest("a length other than that of the body"));
        }
        let sized = !self.body.is_empty() || matches!(&*self.method, "POST" | "PUT" | "PATCH");
        let length = (sized && given.is_none()).then(|| self.body.len().to_string());
        let mut bytes = self.encode_head(length.map(|length| ("Content-Length", length)))?;
        bytes.extend_from_slice(&self.body);
        Ok(bytes)
    }

    /// The bytes of the request up to its body, which goes afterwards, and the length of the body when a field gives it.
    /// Without one, the body goes in chunks: each one is what [`chunk`] gives, and an empty one ends it.
    ///
    /// # Errors
    ///
    /// Those of [`Self::encode`].
    pub fn encode_streamed(&self) -> Result<(Vec<u8>, Option<usize>), HttpError> {
        let given = self.check()?;
        let coding = given.is_none().then(|| ("Transfer-Encoding", CHUNKED.to_owned()));
        Ok((self.encode_head(coding)?, given))
    }

    /// Checks what goes before the body, and gives its length when a field has it.
    fn check(&self) -> Result<Option<usize>, HttpError> {
        if !is_token(&self.method) {
            return Err(HttpError::BadRequest("method"));
        }
        // The whole URL goes to a proxy (RFC 9112, section 3.2.2).
        let target_ok = (self.target.starts_with('/') || self.target.starts_with("http://"))
            && self.target.bytes().all(|b| b.is_ascii_graphic());
        if !target_ok {
            return Err(HttpError::BadRequest("target"));
        }
        let mut hosts = values(&self.headers, "host");
        let host_ok = hosts.next().is_some_and(is_host) && hosts.next().is_none();
        if !host_ok {
            return Err(HttpError::BadRequest("one Host field"));
        }
        if values(&self.headers, TRANSFER_ENCODING).next().is_some() {
            return Err(HttpError::BadRequest("a transfer coding"));
        }
        let mut lengths = values(&self.headers, CONTENT_LENGTH);
        let given = lengths.next();
        let length = given.and_then(fields::decimal);
        if length.is_some() != given.is_some() || lengths.next().is_some() {
            return Err(HttpError::BadRequest("a length other than that of the body"));
        }
        Ok(length)
    }

    fn encode_head(&self, framing: Option<(&str, String)>) -> Result<Vec<u8>, HttpError> {
        let mut out = format!("{} {} {VERSION}\r\n", self.method, self.target);
        for (name, value) in &self.headers {
            if !is_token(name) || !is_field_value(value) {
                return Err(HttpError::BadRequest("field"));
            }
            let _ = write!(out, "{name}: {value}\r\n");
        }
        if let Some((name, value)) = framing {
            let _ = write!(out, "{name}: {value}\r\n");
        }
        out.push_str("\r\n");
        Ok(out.into_bytes())
    }
}

/// A chunk of a body (RFC 9112, section 7.1). An empty one is the end of the body.
#[must_use]
pub fn chunk(data: &[u8]) -> Vec<u8> {
    [format!("{:x}\r\n", data.len()).as_bytes(), data, CRLF].concat()
}

/// A response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// Status code.
    pub status: u16,
    /// Reason phrase.
    pub reason: String,
    /// Fields, in order.
    pub headers: Vec<(String, String)>,
    /// Body, without its framing.
    pub body: Vec<u8>,
}

impl Response {
    /// The first field named `name`, ignoring case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// How much a reader takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Most bytes of the status line and fields.
    pub max_head: usize,
    /// Most bytes of the body.
    pub max_body: usize,
    /// Most fields.
    pub max_fields: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_head: MAX_HEAD, max_body: MAX_BODY, max_fields: MAX_FIELDS }
    }
}

/// How the body ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framing {
    /// Bytes that have not arrived.
    Length(usize),
    Chunked(Chunked),
    UntilClose,
}

#[derive(Debug)]
enum State {
    Head,
    Body { head: Response, framing: Framing },
    Failed(HttpError),
    Done,
}

/// Reads one response.
#[derive(Debug)]
pub struct ResponseReader {
    limits: Limits,
    /// The request was `HEAD`: no response has a body.
    head_request: bool,
    input: Input,
    state: State,
    /// The server leaves the connection open after the response, and says where the response ends.
    keeps: bool,
}

pub(crate) fn malformed(what: &'static str) -> HttpError {
    HttpError::Malformed(what)
}

fn parse_head(head: &[u8], limits: Limits) -> Result<(Response, bool), HttpError> {
    let text = std::str::from_utf8(head).map_err(|_| malformed("not UTF-8"))?;
    let mut lines = text.strip_suffix("\r\n\r\n").unwrap_or(text).split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let (version, rest) = status_line.split_once(' ').ok_or(malformed("status line"))?;
    // HTTP/1.0 answers too (RFC 9112, 2.6): OpenSSL's OCSP responder sends them.
    if version != VERSION && version != VERSION_1_0 {
        return Err(malformed("version"));
    }
    let (code, reason) = rest.split_once(' ').unwrap_or((rest, ""));
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(malformed("status code"));
    }
    if !is_field_value(reason) {
        return Err(malformed("reason phrase"));
    }
    let status = code.bytes().fold(0u16, |n, d| n * 10 + u16::from(d - b'0'));
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() == limits.max_fields {
            return Err(HttpError::TooLarge("fields"));
        }
        headers.push(parse_line(line).map_err(malformed)?);
    }
    let r = Response { status, reason: reason.to_owned(), headers, body: Vec::new() };
    Ok((r, version == VERSION_1_0))
}

/// How the body of `r` ends (RFC 9112, section 6.3).
fn framing(r: &Response, http10: bool, head_request: bool) -> Result<Option<Framing>, HttpError> {
    if head_request || matches!(r.status, SWITCHING_PROTOCOLS | 204 | 304) {
        return Ok(None);
    }
    let codings: Vec<&str> = values(&r.headers, TRANSFER_ENCODING).collect();
    let lengths: Vec<&str> = values(&r.headers, CONTENT_LENGTH).collect();
    match (codings.as_slice(), lengths.as_slice()) {
        ([], []) => Ok(Some(Framing::UntilClose)),
        ([], [one]) => {
            fields::decimal(one).map(|n| Some(Framing::Length(n))).ok_or(malformed("length"))
        }
        ([], _) => Err(malformed("two lengths")),
        ([_, ..], [_, ..]) => Err(malformed("both a length and a transfer coding")),
        ([one], []) if one.eq_ignore_ascii_case(CHUNKED) && !http10 => {
            Ok(Some(Framing::Chunked(Chunked::default())))
        }
        (_, []) => Err(malformed("transfer coding")),
    }
}

impl ResponseReader {
    /// A reader of the response to a request other than `HEAD`.
    #[must_use]
    pub fn new(limits: Limits) -> ResponseReader {
        ResponseReader {
            limits,
            head_request: false,
            input: Input::default(),
            state: State::Head,
            keeps: false,
        }
    }

    /// A reader of the response to a request of `method`: a `HEAD` gets no body.
    #[must_use]
    pub fn for_method(method: &str, limits: Limits) -> ResponseReader {
        ResponseReader { head_request: method == HEAD, ..ResponseReader::new(limits) }
    }

    /// Takes `bytes`; the response once it is whole.
    ///
    /// # Errors
    ///
    /// [`HttpError::Malformed`] when the response breaks the grammar and [`HttpError::TooLarge`] when it passes
    /// a limit; once it fails, every later call gives the same error. [`HttpError::Truncated`] when it was
    /// already given.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Option<Response>, HttpError> {
        if let State::Failed(e) = &self.state {
            return Err(*e);
        }
        self.input.feed(bytes);
        let r = self.advance();
        if let Err(e) = &r {
            self.state = State::Failed(*e);
        }
        r
    }

    /// The connection closed: the response if its body ends there.
    ///
    /// # Errors
    ///
    /// [`HttpError::Truncated`] when the response had not ended, and the error the reader failed with, if any.
    pub fn finish(&mut self) -> Result<Response, HttpError> {
        match std::mem::replace(&mut self.state, State::Done) {
            State::Body { head, framing: Framing::UntilClose } => Ok(head),
            State::Failed(e) => {
                self.state = State::Failed(e);
                Err(e)
            }
            _ => Err(HttpError::Truncated),
        }
    }

    /// The bytes that arrived after the response: of the new protocol after a 101, and otherwise of a
    /// connection that no other request may use.
    #[must_use]
    pub fn rest(&self) -> &[u8] {
        self.input.rest()
    }

    /// The response whose body has not ended, for who takes its body while it comes: what is taken from it is not in
    /// the whole response.
    pub fn partial(&mut self) -> Option<&mut Response> {
        match &mut self.state {
            State::Body { head, .. } => Some(head),
            _ => None,
        }
    }

    /// Whether another request may use the connection: the response ended, the server does not close after it, and
    /// nothing came behind it.
    #[must_use]
    pub fn keeps_alive(&self) -> bool {
        self.keeps && matches!(self.state, State::Done) && self.rest().is_empty()
    }

    fn advance(&mut self) -> Result<Option<Response>, HttpError> {
        loop {
            match std::mem::replace(&mut self.state, State::Done) {
                State::Head => {
                    let Some(end) = self.input.until(HEAD_END) else {
                        if self.input.rest().len() > self.limits.max_head {
                            return Err(HttpError::TooLarge("head"));
                        }
                        self.state = State::Head;
                        return Ok(None);
                    };
                    if end > self.limits.max_head {
                        return Err(HttpError::TooLarge("head"));
                    }
                    let (head, http10) = parse_head(self.input.take(end), self.limits)?;
                    if (100..200).contains(&head.status) && head.status != SWITCHING_PROTOCOLS {
                        self.state = State::Head;
                        continue;
                    }
                    let framing = framing(&head, http10, self.head_request)?;
                    self.keeps = !http10
                        && head.status != SWITCHING_PROTOCOLS
                        && framing != Some(Framing::UntilClose)
                        && !fields::lists(&head.headers, CONNECTION, CLOSE);
                    match framing {
                        None => return Ok(Some(head)),
                        Some(Framing::Length(n)) if n > self.limits.max_body => {
                            return Err(HttpError::TooLarge("body"));
                        }
                        Some(framing) => self.state = State::Body { head, framing },
                    }
                }
                State::Body { head, framing } => return self.body(head, framing),
                State::Failed(e) => return Err(e),
                State::Done => return Err(HttpError::Truncated),
            }
        }
    }

    fn body(
        &mut self,
        mut head: Response,
        mut framing: Framing,
    ) -> Result<Option<Response>, HttpError> {
        let whole = match &mut framing {
            Framing::Length(left) => {
                let data = self.input.take(*left);
                head.body.extend_from_slice(data);
                *left -= data.len();
                *left == 0
            }
            Framing::UntilClose => {
                head.body.extend_from_slice(self.input.take(usize::MAX));
                if head.body.len() > self.limits.max_body {
                    return Err(HttpError::TooLarge("body"));
                }
                false
            }
            Framing::Chunked(chunks) => {
                chunks.read(&mut self.input, &mut head.body, self.limits)?
            }
        };
        if whole {
            return Ok(Some(head));
        }
        self.state = State::Body { head, framing };
        Ok(None)
    }
}
