//! The handover of listeners between an old and a new process. The old process serves its listening
//! descriptors over a Unix socket; the new one takes them, answers, and the old one stops accepting. This module holds
//! the messages, encoded and decoded without I/O: bodies of lines `name\taddress\n`, one per descriptor in the order
//! they travel, the one that says that there are no more, and the reply `ok\n` or `error <reason>\n`.

use std::fmt;
use std::net::SocketAddr;

/// The body after that of the last descriptors.
pub const END: &[u8] = b"end\n";

/// One listening descriptor of the message: the listener's name and address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The listener's name, as `LISTEN_FDNAMES` names it.
    pub name: String,
    /// The address it listens on.
    pub address: SocketAddr,
}

/// The new process's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// It took the descriptors: the old process stops accepting.
    Ok,
    /// It did not, and why: the old process keeps serving.
    Error(String),
}

/// A message that does not follow the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageError(String);

impl fmt::Display for MessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the handover message is malformed: {}", self.0)
    }
}

impl std::error::Error for MessageError {}

/// The body of a message carrying `entries`.
#[must_use]
pub fn encode_body(entries: &[Entry]) -> Vec<u8> {
    let mut body = String::new();
    for entry in entries {
        body.push_str(&entry.name);
        body.push('\t');
        body.push_str(&entry.address.to_string());
        body.push('\n');
    }
    body.into_bytes()
}

/// The entries of a body.
///
/// # Errors
///
/// A body that is not text, a line without its newline, an empty name or a missing or invalid address.
pub fn decode_body(body: &[u8]) -> Result<Vec<Entry>, MessageError> {
    let text = std::str::from_utf8(body).map_err(|_| MessageError("the body is not text".into()))?;
    if !text.is_empty() && !text.ends_with('\n') {
        return Err(MessageError("the last line has no newline".into()));
    }
    text.lines()
        .map(|line| {
            let (name, address) = line.split_once('\t').ok_or_else(|| MessageError(format!("`{line}` has no tab")))?;
            if name.is_empty() {
                return Err(MessageError(format!("`{line}` has no name")));
            }
            let address = address.parse().map_err(|_| MessageError(format!("`{address}` is not an address")))?;
            Ok(Entry { name: name.to_owned(), address })
        })
        .collect()
}

/// The bytes of `reply`.
#[must_use]
pub fn encode_reply(reply: &Reply) -> Vec<u8> {
    match reply {
        Reply::Ok => b"ok\n".to_vec(),
        Reply::Error(reason) => format!("error {reason}\n").into_bytes(),
    }
}

/// The reply of `bytes`.
///
/// # Errors
///
/// Bytes that are neither `ok\n` nor `error <reason>\n`.
pub fn decode_reply(bytes: &[u8]) -> Result<Reply, MessageError> {
    let text = std::str::from_utf8(bytes).map_err(|_| MessageError("the reply is not text".into()))?;
    let line = text.strip_suffix('\n').ok_or_else(|| MessageError("the reply has no newline".into()))?;
    match line {
        "ok" => Ok(Reply::Ok),
        _ => line
            .strip_prefix("error ")
            .map(|reason| Reply::Error(reason.to_owned()))
            .ok_or_else(|| MessageError(format!("`{line}` is not a reply"))),
    }
}
