//! The request that starts a WebSocket and its answer (RFC 6455, section 4), with what the two sides agree.

use std::fmt;

use rt_crypto::sha1;
use rt_std_encoding::base64::{self, Options};

/// What the server adds to the key of the client before its hash (RFC 6455, section 1.3).
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/// The only version (RFC 6455, section 4.1).
const VERSION: &str = "13";
const DEFLATE: &str = "permessage-deflate";
/// The parameters by which each side forgets the window after each message (RFC 7692, section 7.1.1).
const FORGET: [&str; 2] = ["server_no_context_takeover", "client_no_context_takeover"];
/// The parameters with the window of what each side sends, as a power of two (RFC 7692, section 7.1.2).
const SERVER_WINDOW: &str = "server_max_window_bits";
const CLIENT_WINDOW: &str = "client_max_window_bits";
const SMALLEST_WINDOW: u8 = 8;
const LARGEST_WINDOW: u8 = 15;
/// The bytes of a key.
pub const KEY: usize = 16;

const UPGRADE: &str = "Upgrade";
const CONNECTION: &str = "Connection";
const SEC_KEY: &str = "Sec-WebSocket-Key";
const SEC_VERSION: &str = "Sec-WebSocket-Version";
const SEC_PROTOCOL: &str = "Sec-WebSocket-Protocol";
const SEC_EXTENSIONS: &str = "Sec-WebSocket-Extensions";
const SEC_ACCEPT: &str = "Sec-WebSocket-Accept";

type Fields = Vec<(String, String)>;

/// What the two sides agreed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Agreed {
    /// The protocol of the program, if they chose one.
    pub protocol: Option<String>,
    /// When the messages may be compressed, the window of what this side sends: the power of two of its bytes.
    pub compress: Option<u8>,
}

/// Why a request or an answer starts no WebSocket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The request asks for no WebSocket: the answer is 426 with `Upgrade: websocket`.
    NotAnUpgrade,
    /// The request breaks the protocol: the answer is 400.
    Request(&'static str),
    /// The request is of another version: the answer is 426 with `Sec-WebSocket-Version: 13`.
    Version,
    /// The answer of the server is not one that starts a WebSocket.
    Answer(&'static str),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnUpgrade => f.write_str("the request asks for no WebSocket"),
            Self::Request(what) => write!(f, "the request of a WebSocket is wrong: {what}"),
            Self::Version => f.write_str("the request is of another version of WebSocket"),
            Self::Answer(what) => write!(f, "the server starts no WebSocket: {what}"),
        }
    }
}

impl std::error::Error for Refused {}

fn values<'a>(fields: &'a [(String, String)], name: &'a str) -> impl Iterator<Item = &'a str> {
    fields.iter().filter(move |(field, _)| field.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
}

/// The value of a field that comes once at most.
fn single<'a>(fields: &'a [(String, String)], name: &'a str) -> Result<Option<&'a str>, &'static str> {
    let mut all = values(fields, name);
    let first = all.next();
    if all.next().is_some() { Err("a field that comes twice") } else { Ok(first) }
}

/// The elements of a list that may come in several fields.
fn list<'a>(fields: &'a [(String, String)], name: &'a str) -> impl Iterator<Item = &'a str> {
    values(fields, name).flat_map(|value| value.split(',')).map(str::trim).filter(|element| !element.is_empty())
}

fn lists(fields: &[(String, String)], name: &str, option: &str) -> bool {
    list(fields, name).any(|element| element.eq_ignore_ascii_case(option))
}

fn text_of(data: &[u8]) -> String {
    String::from_utf8_lossy(&base64::encode(data, false, true)).into_owned()
}

/// What proves that the server read the key.
fn accept_of(key: &str) -> String {
    text_of(sha1(format!("{key}{GUID}").as_bytes()).as_ref())
}

fn field(name: &str, value: impl Into<String>) -> (String, String) {
    (name.to_owned(), value.into())
}

/// What an element of `Sec-WebSocket-Extensions` says of a compression that this crate can do.
#[derive(Default)]
struct Deflate<'a> {
    /// The names of its parameters.
    names: Vec<&'a str>,
    /// The largest window of what the server sends.
    server: Option<u8>,
    /// That of the client; in an offer it may have no size.
    client: Option<u8>,
}

/// The compression that `element` is; none when it is another extension, or one with other parameters.
fn deflate_of(element: &str) -> Option<Deflate<'_>> {
    let mut parts = element.split(';').map(str::trim);
    if parts.next() != Some(DEFLATE) {
        return None;
    }
    let mut found = Deflate::default();
    for part in parts {
        let (name, value) =
            part.split_once('=').map_or((part, None), |(name, value)| (name.trim(), Some(value.trim())));
        if found.names.contains(&name) {
            return None;
        }
        found.names.push(name);
        match (name, value) {
            (SERVER_WINDOW, Some(bits)) => found.server = Some(window(bits)?),
            (CLIENT_WINDOW, Some(bits)) => found.client = Some(window(bits)?),
            (CLIENT_WINDOW, None) => {}
            (name, None) if FORGET.contains(&name) => {}
            _ => return None,
        }
    }
    Some(found)
}

fn window(bits: &str) -> Option<u8> {
    let bits = bits.trim_matches('"');
    let is_number = !bits.starts_with(['0', '+']);
    bits.parse().ok().filter(|bits| is_number && (SMALLEST_WINDOW..=LARGEST_WINDOW).contains(bits))
}

/// Whether a client can read what the server answers: without its promise, each message could need the ones before it. The
/// window of an answer has a size.
fn is_answer(deflate: &Deflate<'_>) -> bool {
    deflate.names.contains(&FORGET[0]) && (deflate.client.is_some() || !deflate.names.contains(&CLIENT_WINDOW))
}

/// The compression with the two parameters of [`FORGET`].
fn deflate_offer() -> String {
    format!("{DEFLATE}; {}; {}", FORGET[0], FORGET[1])
}

/// The side of the server: the fields of the answer 101, and what it agrees to. `protocols` goes in the order that the
/// server prefers.
///
/// # Errors
///
/// [`Refused::NotAnUpgrade`], [`Refused::Request`] and [`Refused::Version`].
pub fn accept(
    method: &str,
    fields: &[(String, String)],
    protocols: &[String],
    compress: bool,
) -> Result<(Fields, Agreed), Refused> {
    if method != "GET" || !lists(fields, UPGRADE, "websocket") || !lists(fields, CONNECTION, UPGRADE) {
        return Err(Refused::NotAnUpgrade);
    }
    if single(fields, SEC_VERSION).map_err(Refused::Request)? != Some(VERSION) {
        return Err(Refused::Version);
    }
    let key = single(fields, SEC_KEY).map_err(Refused::Request)?.ok_or(Refused::Request("no key"))?;
    let strict = Options { url: false, strict: true };
    if base64::decode(key.as_bytes(), strict).map_or(0, |key| key.len()) != KEY {
        return Err(Refused::Request("a key that is not of 16 bytes"));
    }
    let offered = |protocol: &&String| list(fields, SEC_PROTOCOL).any(|name| name == *protocol);
    let protocol = protocols.iter().find(offered).cloned();
    let deflate = if compress { list(fields, SEC_EXTENSIONS).find_map(deflate_of) } else { None };
    let mut answer = vec![field(UPGRADE, "websocket"), field(CONNECTION, UPGRADE), field(SEC_ACCEPT, accept_of(key))];
    answer.extend(protocol.iter().map(|protocol| field(SEC_PROTOCOL, protocol)));
    if let Some(deflate) = &deflate {
        // A client that names a window needs it in the answer.
        let window = deflate.server.map(|bits| format!("; {SERVER_WINDOW}={bits}")).unwrap_or_default();
        answer.push(field(SEC_EXTENSIONS, deflate_offer() + &window));
    }
    let compress = deflate.map(|deflate| deflate.server.unwrap_or(LARGEST_WINDOW));
    Ok((answer, Agreed { protocol, compress }))
}

/// The request of a client, which waits for its answer.
#[derive(Clone, Debug)]
pub struct Request {
    key: String,
    protocols: Vec<String>,
    compress: bool,
}

impl Request {
    /// A request with a random `key`. The protocols are different tokens, which the caller has checked.
    #[must_use]
    pub fn new(key: [u8; KEY], protocols: Vec<String>, compress: bool) -> Self {
        Self { key: text_of(&key), protocols, compress }
    }

    /// The fields that a `GET` needs besides `Host` and those of the program.
    #[must_use]
    pub fn fields(&self) -> Fields {
        let mut fields = vec![
            field(UPGRADE, "websocket"),
            field(CONNECTION, UPGRADE),
            field(SEC_KEY, &self.key),
            field(SEC_VERSION, VERSION),
        ];
        if !self.protocols.is_empty() {
            fields.push(field(SEC_PROTOCOL, self.protocols.join(", ")));
        }
        if self.compress {
            // The server may ask for messages with a smaller window.
            fields.push(field(SEC_EXTENSIONS, format!("{}; {CLIENT_WINDOW}", deflate_offer())));
        }
        fields
    }

    /// What the answer of the server agrees to.
    ///
    /// # Errors
    ///
    /// [`Refused::Answer`] when it starts no WebSocket or gives what nobody asked for (RFC 6455, section 4.1).
    pub fn check(&self, status: u16, fields: &[(String, String)]) -> Result<Agreed, Refused> {
        let wrong = |what| Err(Refused::Answer(what));
        if status != 101 {
            return wrong("the status is not 101");
        }
        if !lists(fields, UPGRADE, "websocket") || !lists(fields, CONNECTION, UPGRADE) {
            return wrong("the connection does not change to WebSocket");
        }
        if single(fields, SEC_ACCEPT).map_err(Refused::Answer)? != Some(accept_of(&self.key).as_str()) {
            return wrong("the answer is not for this key");
        }
        let protocol = single(fields, SEC_PROTOCOL).map_err(Refused::Answer)?.map(str::to_owned);
        if protocol.as_ref().is_some_and(|protocol| !self.protocols.contains(protocol)) {
            return wrong("a protocol that was not offered");
        }
        let extensions: Vec<&str> = list(fields, SEC_EXTENSIONS).collect();
        let compress = match extensions.as_slice() {
            [one] if self.compress => deflate_of(one).filter(is_answer),
            _ => None,
        };
        if compress.is_none() && !extensions.is_empty() {
            return wrong("an extension that was not offered");
        }
        let compress = compress.map(|deflate| deflate.client.unwrap_or(LARGEST_WINDOW));
        Ok(Agreed { protocol, compress })
    }
}
