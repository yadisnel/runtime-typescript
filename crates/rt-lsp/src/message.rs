//! The messages of the protocol: JSON-RPC 2.0 after a `Content-Length` header.

use std::io::{self, BufRead, Read as _, Write};

use rt_json_core::{Object, Value};

/// The bytes a message may have, and those of its headers.
const MAX_MESSAGE: u64 = 64 << 20;
const MAX_HEADERS: u64 = 8 << 10;

/// The error codes of JSON-RPC and of the protocol that the server gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    /// The message is not JSON.
    Parse,
    /// The message is not one of JSON-RPC.
    InvalidRequest,
    /// The server has no such method.
    MethodNotFound,
    /// The parameters are not those of the method.
    InvalidParams,
    /// The server failed.
    Internal,
    /// A request before `initialize`.
    NotInitialized,
    /// The client no longer wants the answer.
    Cancelled,
    /// The request is right and cannot be done, as a rename to a name that is taken.
    RequestFailed,
}

impl ErrorCode {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> i64 {
        match self {
            Self::Parse => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound => -32601,
            Self::InvalidParams => -32602,
            Self::Internal => -32603,
            Self::NotInitialized => -32002,
            Self::Cancelled => -32800,
            Self::RequestFailed => -32803,
        }
    }
}

/// What a client sends.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// It waits for a response with the same id.
    Request {
        /// A number or a string.
        id: Value,
        /// The method.
        method: String,
        /// The parameters; `null` when there are none.
        params: Value,
    },
    /// It waits for nothing.
    Notification {
        /// The method.
        method: String,
        /// The parameters; `null` when there are none.
        params: Value,
    },
    /// The answer to a request of the server.
    Response,
}

/// Reads the text of the next message; none at the end of the input.
///
/// # Errors
///
/// Those of the input, and `InvalidData` for headers without a length, or a message or headers over the limit. After
/// one, the place where the next message starts is not known.
pub fn read(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let wrong = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let mut headers = input.by_ref().take(MAX_HEADERS);
    let mut length = None;
    let mut any = false;
    loop {
        let mut line = Vec::new();
        if headers.read_until(b'\n', &mut line)? == 0 {
            let ended = !any && headers.limit() > 0;
            return if ended { Ok(None) } else { Err(wrong("the headers of a message do not end")) };
        }
        any = true;
        let line = String::from_utf8_lossy(&line);
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("Content-Length")
        {
            length = value.trim().parse::<u64>().ok();
        }
    }
    let length = length.ok_or_else(|| wrong("a message without `Content-Length`"))?;
    if length > MAX_MESSAGE {
        return Err(wrong("a message of more than 64 MiB"));
    }
    let mut text = Vec::new();
    if input.by_ref().take(length).read_to_end(&mut text)? as u64 != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Some(text))
}

/// Writes a message.
///
/// # Errors
///
/// Those of the output.
pub fn write(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let text = rt_json_core::to_string(message).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    write!(output, "Content-Length: {}\r\n\r\n{text}", text.len())?;
    output.flush()
}

impl Message {
    /// The message of a text.
    ///
    /// # Errors
    ///
    /// The response for a text that is not a message.
    pub fn parse(text: &[u8]) -> Result<Self, Value> {
        let refuse = |id: &Value, code, why: &str| failure(id.clone(), code, why);
        let value = rt_json_core::parse(text).map_err(|e| refuse(&Value::Null, ErrorCode::Parse, &e.to_string()))?;
        let id = value.get("id").filter(|id| id.as_i64().is_some() || id.as_str().is_some());
        if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(refuse(id.unwrap_or(&Value::Null), ErrorCode::InvalidRequest, "not a message of JSON-RPC 2.0"));
        }
        let Some(method) = value.get("method").and_then(Value::as_str).map(str::to_owned) else {
            let answers = value.get("result").is_some() || value.get("error").is_some();
            let why = "a message without a method";
            let refused = || refuse(id.unwrap_or(&Value::Null), ErrorCode::InvalidRequest, why);
            return if answers { Ok(Self::Response) } else { Err(refused()) };
        };
        let params = value.get("params").cloned().unwrap_or(Value::Null);
        match (value.get("id"), id) {
            (None, _) => Ok(Self::Notification { method, params }),
            (Some(_), Some(id)) => Ok(Self::Request { id: id.clone(), method, params }),
            (Some(_), None) => Err(refuse(&Value::Null, ErrorCode::InvalidRequest, "the id is a number or a string")),
        }
    }
}

/// An object with these members.
#[must_use]
pub fn object<'n>(members: impl IntoIterator<Item = (&'n str, Value)>) -> Value {
    let mut object = Object::new();
    for (name, value) in members {
        object.insert(name, value);
    }
    Value::Object(object)
}

/// The answer to a request.
#[must_use]
pub fn success(id: Value, result: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("id", id), ("result", result)])
}

/// The answer to a request that fails.
#[must_use]
pub fn failure(id: Value, code: ErrorCode, message: &str) -> Value {
    let error = object([("code", code.number().into()), ("message", message.into())]);
    object([("jsonrpc", "2.0".into()), ("id", id), ("error", error)])
}

/// A message of the server that the editor answers.
#[must_use]
pub fn request(id: Value, method: &str, params: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("id", id), ("method", method.into()), ("params", params)])
}

/// A message of the server that waits for nothing.
#[must_use]
pub fn notification(method: &str, params: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)])
}
