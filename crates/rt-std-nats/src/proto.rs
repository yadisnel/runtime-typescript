//! The operations of the protocol: a line, and the content of a message.

use std::fmt;
use std::ops::Range;

use rt_json_core::{Value, parse};

/// The longest line, in bytes. The longest one is `INFO`, with the addresses of a cluster.
const LONGEST_LINE: usize = 1024 * 1024;
/// The longest message that a server can be set to take, in bytes.
const LONGEST_MESSAGE: usize = 64 * 1024 * 1024;
const HEADERS_START: &str = "NATS/1.0";

/// Why a connection or a message is of no use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Bytes that are not of the protocol.
    Malformed,
    /// A line or a message longer than the client takes.
    TooLong,
    /// The server closes the connection, with its reason.
    Server(String),
    /// A subject with an empty part, spaces, or wildcards where there are none.
    Subject,
    /// A header with a line break, or a name with a colon.
    Header,
    /// A message longer than the server takes, which is this many bytes.
    Payload(usize),
    /// Too many bytes wait for a connection.
    Full,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed => f.write_str("the server sent bytes that are not of NATS"),
            Error::TooLong => f.write_str("the server sent a message longer than the limit"),
            Error::Server(text) => write!(f, "the server closed the connection: {text}"),
            Error::Subject => f.write_str("the subject has an empty part, a space or a wildcard"),
            Error::Header => f.write_str("a header has a line break, or a colon in its name"),
            Error::Payload(most) => write!(f, "the message is longer than the {most} bytes that the server takes"),
            Error::Full => f.write_str("too many messages wait for a connection"),
        }
    }
}

impl std::error::Error for Error {}

/// The names and the values of the headers of a message.
pub type Headers = Vec<(String, String)>;

/// A message of the server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// Its subject.
    pub subject: String,
    /// Where a reply goes.
    pub reply: Option<String>,
    /// The code and the text of a message of the server itself, such as 503 when nobody hears a request.
    pub status: Option<(u16, String)>,
    /// The headers.
    pub headers: Headers,
    /// The content.
    pub payload: Vec<u8>,
}

impl Message {
    /// The first value of a header.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }

    /// The bytes that it takes while nobody reads it. An empty one takes some too.
    pub(crate) fn held(&self) -> usize {
        let of_header = |(name, value): &(String, String)| size_of::<(String, String)>() + name.len() + value.len();
        size_of::<Self>()
            + self.subject.len()
            + self.reply.as_ref().map_or(0, String::len)
            + self.status.as_ref().map_or(0, |(_, text)| text.len())
            + self.headers.iter().map(of_header).sum::<usize>()
            + self.payload.len()
    }
}

pub(crate) fn header<'a>(headers: &'a Headers, name: &str) -> Option<&'a str> {
    headers.iter().find(|(found, _)| found.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

/// What a server says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    /// The longest message that it takes, in bytes.
    pub max_payload: usize,
    /// Whether the connection goes on over TLS.
    pub tls_required: bool,
    /// The text that a key signs.
    pub nonce: Option<String>,
    /// The addresses of the other servers of the cluster.
    pub servers: Vec<String>,
    /// Whether the server is about to stop, and the clients go to another one.
    pub is_leaving: bool,
}

impl Info {
    fn read(text: &[u8]) -> Result<Self, Error> {
        let value = parse(text).map_err(|_| Error::Malformed)?;
        value.as_object().ok_or(Error::Malformed)?;
        let flag = |name| value.get(name).and_then(Value::as_bool).unwrap_or(false);
        let most = value.get("max_payload").and_then(Value::as_u64).and_then(|most| usize::try_from(most).ok());
        let servers = value.get("connect_urls").and_then(Value::as_array).unwrap_or_default();
        Ok(Self {
            max_payload: most.unwrap_or(LONGEST_MESSAGE),
            tls_required: flag("tls_required"),
            nonce: value.get("nonce").and_then(Value::as_str).map(str::to_owned),
            servers: servers.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            is_leaving: flag("ldm"),
        })
    }
}

/// An operation of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// What the server says of itself, at the start and when its cluster changes.
    Info(Info),
    /// A message for a subscription.
    Message(u64, Message),
    /// The server asks whether the client is there.
    Ping,
    /// The answer to a `PING`: the server has read all that came before it.
    Pong,
    /// An operation that was right.
    Ok,
    /// An error, without its quotes.
    Error(String),
}

/// A message whose content is on its way.
#[derive(Debug)]
struct Pending {
    sid: u64,
    message: Message,
    headers: usize,
    length: usize,
}

/// Reads operations from the bytes of a connection, in pieces of any length.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Where the bytes that were not read start.
    at: usize,
    /// Where the search for the end of a line goes on.
    seen: usize,
    pending: Option<Pending>,
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, Error> {
    if text.bytes().all(|byte| byte.is_ascii_digit()) {
        text.parse().map_err(|_| Error::Malformed)
    } else {
        Err(Error::Malformed)
    }
}

/// The line of `MSG` or of `HMSG`.
fn pending(words: &[&str], has_headers: bool) -> Result<Pending, Error> {
    let (subject, sid, reply, lengths) = match (words, has_headers) {
        ([subject, sid, length], false) => (subject, sid, None, ["0", *length]),
        ([subject, sid, reply, length], false) => (subject, sid, Some(reply), ["0", *length]),
        ([subject, sid, headers, length], true) => (subject, sid, None, [*headers, *length]),
        ([subject, sid, reply, headers, length], true) => (subject, sid, Some(reply), [*headers, *length]),
        _ => return Err(Error::Malformed),
    };
    let (headers, length) = (number(lengths[0])?, number(lengths[1])?);
    if length > LONGEST_MESSAGE {
        return Err(Error::TooLong);
    }
    if headers > length {
        return Err(Error::Malformed);
    }
    let reply = reply.map(|reply| (*reply).to_owned());
    let message = Message { subject: (*subject).to_owned(), reply, ..Message::default() };
    Ok(Pending { sid: number(sid)?, message, headers, length })
}

/// Whether `Headers` takes a header.
fn is_header(name: &str, value: &str) -> bool {
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
    !name.is_empty() && name.bytes().all(fits) && !value.contains(['\0', '\r', '\n'])
}

/// The status and the headers of a message. The server does not look at what another program wrote there, so a line
/// that is not a header is left out: the message and the connection are good.
pub(crate) fn read_headers(bytes: &[u8]) -> (Option<(u16, String)>, Headers) {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.split("\r\n");
    let first = lines.next().and_then(|first| first.strip_prefix(HEADERS_START)).unwrap_or_default().trim();
    let (code, said) = first.split_once(' ').unwrap_or((first, ""));
    let status = number(code).ok().map(|code| (code, said.trim().to_owned()));
    let headers = lines.filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        let value = value.trim();
        is_header(name, value).then(|| (name.to_owned(), value.to_owned()))
    });
    (status, headers.collect())
}

fn operation(line: &str) -> Result<Result<Operation, Pending>, Error> {
    let line = line.trim();
    let (name, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
    let words = || rest.split([' ', '\t']).filter(|word| !word.is_empty()).collect::<Vec<_>>();
    Ok(Ok(match name.to_ascii_uppercase().as_str() {
        "MSG" => return pending(&words(), false).map(Err),
        "HMSG" => return pending(&words(), true).map(Err),
        "INFO" => Operation::Info(Info::read(rest.as_bytes())?),
        "PING" => Operation::Ping,
        "PONG" => Operation::Pong,
        "+OK" => Operation::Ok,
        "-ERR" => Operation::Error(rest.trim().trim_matches('\'').to_owned()),
        _ => return Err(Error::Malformed),
    }))
}

impl Decoder {
    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        // What was read leaves when it is most of the buffer, so each byte moves once at most on average.
        if self.at > self.buffer.len() / 2 {
            self.buffer.drain(..self.at);
            self.seen -= self.at;
            self.at = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// Whether every byte was read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.at == self.buffer.len() && self.pending.is_none()
    }

    /// The next operation, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`] and [`Error::TooLong`]. The connection is closed then.
    pub fn next_operation(&mut self) -> Result<Option<Operation>, Error> {
        if self.pending.is_none() {
            let Some(line) = self.line()? else { return Ok(None) };
            // Another program may publish to a subject that is not UTF-8.
            let line = String::from_utf8_lossy(&self.buffer[line]);
            match operation(&line)? {
                Ok(operation) => return Ok(Some(operation)),
                Err(pending) => self.pending = Some(pending),
            }
        }
        let Some(end) = self.pending.as_ref().map(|pending| self.at + pending.length) else { return Ok(None) };
        let Some(after) = self.buffer.get(end..end + 2) else { return Ok(None) };
        if after != b"\r\n" {
            return Err(Error::Malformed);
        }
        let start = std::mem::replace(&mut self.at, end + 2);
        self.seen = self.at;
        let Some(Pending { sid, mut message, headers, .. }) = self.pending.take() else { return Ok(None) };
        if headers > 0 {
            (message.status, message.headers) = read_headers(&self.buffer[start..start + headers]);
        }
        message.payload = self.buffer[start + headers..end].to_vec();
        Ok(Some(Operation::Message(sid, message)))
    }

    /// Reads a line, without its end.
    fn line(&mut self) -> Result<Option<Range<usize>>, Error> {
        let start = self.at;
        let found = self.buffer[self.seen..].iter().position(|byte| *byte == b'\n').map(|at| self.seen + at);
        self.seen = found.unwrap_or(self.buffer.len());
        if self.seen - start > LONGEST_LINE {
            return Err(Error::TooLong);
        }
        let Some(end) = found else { return Ok(None) };
        self.at = end + 1;
        self.seen = self.at;
        Ok(Some(start..end))
    }
}

/// Whether `subject` is one to publish to, or one to subscribe to when `wildcards` are allowed.
#[must_use]
pub fn is_subject(subject: &str, wildcards: bool) -> bool {
    let fits = |c: char| !c.is_whitespace() && !c.is_control();
    let mut parts = subject.split('.').peekable();
    while let Some(part) = parts.next() {
        let is_wildcard = part == "*" || (part == ">" && parts.peek().is_none());
        let is_right = !part.is_empty() && part != "*" && part != ">" && part.chars().all(fits);
        let is_allowed = is_right || (is_wildcard && wildcards);
        if !is_allowed {
            return false;
        }
    }
    true
}

/// How the subjects that ask `JetStream` for a consumer begin.
const NEW_CONSUMER: &str = "$JS.API.CONSUMER.CREATE.";

/// Adds a message for the server to `out`.
///
/// # Errors
///
/// [`Error::Subject`], [`Error::Header`] and [`Error::Payload`], when it is longer than `most`.
pub fn publish(
    subject: &str,
    reply: Option<&str>,
    headers: &[(&str, &str)],
    payload: &[u8],
    most: usize,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    // The server takes the filter of a new consumer at the end of the subject that asks for it.
    let has_filter = subject.starts_with(NEW_CONSUMER);
    if !is_subject(subject, has_filter) || reply.is_some_and(|reply| !is_subject(reply, false)) {
        return Err(Error::Subject);
    }
    let mut block = String::new();
    for (name, value) in headers {
        let is_name = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_graphic() && byte != b':');
        if !is_name || value.contains(['\r', '\n']) {
            return Err(Error::Header);
        }
        for part in [*name, ": ", value, "\r\n"] {
            block.push_str(part);
        }
    }
    if !headers.is_empty() {
        block = format!("{HEADERS_START}\r\n{block}\r\n");
    }
    let length = block.len() + payload.len();
    if length > most {
        return Err(Error::Payload(most));
    }
    let reply = reply.map(|reply| format!("{reply} ")).unwrap_or_default();
    let line = if headers.is_empty() {
        format!("PUB {subject} {reply}{length}\r\n")
    } else {
        format!("HPUB {subject} {reply}{} {length}\r\n", block.len())
    };
    for part in [line.as_bytes(), block.as_bytes(), payload, b"\r\n"] {
        out.extend_from_slice(part);
    }
    Ok(())
}
