//! The messages of the protocol.

use std::fmt;

use crate::row::Row;

/// The longest message that a server sends: its values have 1 GiB at most.
const LONGEST: usize = (1 << 30) + (64 << 10);

/// Bytes that are not of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the server sent bytes that are not of the protocol of PostgreSQL")
    }
}

impl std::error::Error for Malformed {}

/// An error or a notice of the server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerError {
    /// `ERROR`, `FATAL` or `PANIC`, and in a notice `WARNING` and others, in English when the server says it so.
    pub severity: String,
    /// The `SQLSTATE`.
    pub code: String,
    /// The text for a person.
    pub message: String,
    /// More about it.
    pub detail: Option<String>,
    /// What to do.
    pub hint: Option<String>,
    /// The place in the query, in characters from 1.
    pub position: Option<u32>,
    /// The constraint that failed.
    pub constraint: Option<String>,
    /// The table.
    pub table: Option<String>,
    /// The column.
    pub column: Option<String>,
    /// The function of the server that gave it.
    pub routine: Option<String>,
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for ServerError {}

/// How the server wants to know who the client is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auth {
    /// It knows already.
    Ok,
    /// With the password as it is.
    Cleartext,
    /// With one of these mechanisms of SASL.
    Sasl(Vec<String>),
    /// The next message of the mechanism.
    Continue(Vec<u8>),
    /// The last one.
    Final(Vec<u8>),
    /// Another way, by its number.
    Other(i32),
}

/// A column of a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// The table that it comes from, or 0.
    pub table: u32,
    /// Its place in that table, or 0.
    pub place: i16,
    /// The number of its type.
    pub kind: u32,
}

/// A message of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// About who the client is.
    Auth(Auth),
    /// The process and the key that cancel a query.
    Key(u32, Vec<u8>),
    /// A parameter of the session and its value.
    Parameter(String, String),
    /// The server waits, with the state of the transaction: `I`, `T` or `E`.
    Ready(u8),
    /// A notice.
    Notice(Box<ServerError>),
    /// An error.
    Error(Box<ServerError>),
    /// The types of the parameters of a statement.
    Parameters(Vec<u32>),
    /// The columns of a result.
    Columns(Vec<Column>),
    /// The statement has no result.
    NoData,
    /// A row.
    Row(Row),
    /// The end of a statement, with its tag.
    Complete(String),
    /// The end of an empty query.
    Empty,
    /// The end of a `Parse`, of a `Bind` or of a `Close`.
    Parsed,
    /// See [`Message::Parsed`].
    Bound,
    /// See [`Message::Parsed`].
    Closed,
    /// The server waits for the data of a `COPY`.
    CopyIn,
    /// The data of a `COPY` comes.
    CopyOut,
    /// Some data of a `COPY`.
    CopyData(Vec<u8>),
    /// The end of that data.
    CopyDone,
    /// A notification: its channel and its text.
    Notification(String, String),
    /// The server speaks an older version, or does not know some options.
    Version,
}

/// What is left of a message.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Malformed> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Malformed)?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Malformed> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(Malformed)?;
        self.0 = rest;
        Ok(*taken)
    }

    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, Malformed> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, Malformed> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    /// A text that ends with a zero. The names of an old database can have other letters than those of UTF-8.
    fn text(&mut self) -> Result<String, Malformed> {
        let end = self.0.iter().position(|byte| *byte == 0).ok_or(Malformed)?;
        let text = String::from_utf8_lossy(self.take(end)?).into_owned();
        self.take(1)?;
        Ok(text)
    }

    /// The error, when it is one, or nothing when bytes are left.
    fn end(&self) -> Result<(), Malformed> {
        if self.0.is_empty() { Ok(()) } else { Err(Malformed) }
    }

    fn rest(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0).to_vec()
    }
}

fn read_auth(body: &mut Reader<'_>) -> Result<Auth, Malformed> {
    Ok(match body.u32()?.cast_signed() {
        0 => Auth::Ok,
        3 => Auth::Cleartext,
        10 => {
            let mut names = Vec::new();
            loop {
                let name = body.text()?;
                if name.is_empty() {
                    break Auth::Sasl(names);
                }
                names.push(name);
            }
        }
        11 => Auth::Continue(body.rest()),
        12 => Auth::Final(body.rest()),
        other => {
            body.rest();
            Auth::Other(other)
        }
    })
}

fn read_error(body: &mut Reader<'_>) -> Result<Box<ServerError>, Malformed> {
    let mut error = ServerError::default();
    loop {
        let name = body.u8()?;
        if name == 0 {
            return Ok(Box::new(error));
        }
        let text = body.text()?;
        match name {
            // `V` is the same in English, and it comes after `S`.
            b'S' | b'V' => error.severity = text,
            b'C' => error.code = text,
            b'M' => error.message = text,
            b'D' => error.detail = Some(text),
            b'H' => error.hint = Some(text),
            b'P' => error.position = text.parse().ok(),
            b'n' => error.constraint = Some(text),
            b't' => error.table = Some(text),
            b'c' => error.column = Some(text),
            b'R' => error.routine = Some(text),
            _ => {}
        }
    }
}

fn read_columns(body: &mut Reader<'_>) -> Result<Vec<Column>, Malformed> {
    let count = body.u16()?;
    let mut columns = Vec::new();
    for _ in 0..count {
        let (name, table) = (body.text()?, body.u32()?);
        let (place, kind) = (body.u16()?.cast_signed(), body.u32()?);
        // The size of the type, its modifier and the format, which the client chooses.
        body.take(8)?;
        columns.push(Column { name, table, place, kind });
    }
    Ok(columns)
}

fn read_row(body: &mut Reader<'_>) -> Result<Row, Malformed> {
    let count = body.u16()?;
    let bytes = body.0.to_vec();
    let mut places = Vec::new();
    for _ in 0..count {
        let length = body.u32()?;
        let start = bytes.len() - body.0.len();
        if length == u32::MAX {
            places.push(None);
        } else {
            let length = usize::try_from(length).map_err(|_| Malformed)?;
            body.take(length)?;
            places.push(Some(start..start + length));
        }
    }
    Ok(Row::new(bytes, places))
}

fn read(tag: u8, body: &[u8]) -> Result<Message, Malformed> {
    let mut body = Reader(body);
    let message = match tag {
        b'R' => Message::Auth(read_auth(&mut body)?),
        b'K' => Message::Key(body.u32()?, body.rest()),
        b'S' => Message::Parameter(body.text()?, body.text()?),
        b'Z' => Message::Ready(body.u8()?),
        b'N' => Message::Notice(read_error(&mut body)?),
        b'E' => Message::Error(read_error(&mut body)?),
        b't' => {
            let count = body.u16()?;
            Message::Parameters((0..count).map(|_| body.u32()).collect::<Result<_, _>>()?)
        }
        b'T' => Message::Columns(read_columns(&mut body)?),
        b'n' => Message::NoData,
        b'D' => Message::Row(read_row(&mut body)?),
        b'C' => Message::Complete(body.text()?),
        b'I' => Message::Empty,
        b'1' => Message::Parsed,
        b'2' => Message::Bound,
        b'3' => Message::Closed,
        b'G' | b'H' => {
            body.rest();
            if tag == b'G' { Message::CopyIn } else { Message::CopyOut }
        }
        b'd' => Message::CopyData(body.rest()),
        b'c' => Message::CopyDone,
        b'A' => {
            body.u32()?;
            Message::Notification(body.text()?, body.text()?)
        }
        b'v' => {
            body.rest();
            Message::Version
        }
        _ => return Err(Malformed),
    };
    body.end()?;
    Ok(message)
}

/// The bytes that came, and the messages in them.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Where the next message starts.
    start: usize,
}

impl Decoder {
    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        if self.start > 0 {
            self.buffer.drain(..self.start);
            self.start = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// Whether every byte was read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.buffer.len()
    }

    /// The only byte that a server sends without a message: its answer to the question about TLS.
    pub fn take_byte(&mut self) -> Option<u8> {
        let byte = self.buffer.get(self.start).copied()?;
        self.start += 1;
        Some(byte)
    }

    /// The next message, or `None` when it has not come whole.
    ///
    /// # Errors
    ///
    /// [`Malformed`]. Nothing of what comes after makes sense then.
    pub fn next_message(&mut self) -> Result<Option<Message>, Malformed> {
        let Some((head, rest)) = self.buffer[self.start..].split_first_chunk::<5>() else { return Ok(None) };
        let [tag, length @ ..] = *head;
        let length = usize::try_from(u32::from_be_bytes(length)).map_err(|_| Malformed)?;
        if !(4..=LONGEST).contains(&length) {
            return Err(Malformed);
        }
        let Some(body) = rest.get(..length - 4) else { return Ok(None) };
        let message = read(tag, body)?;
        self.start += length + 1;
        Ok(Some(message))
    }
}

/// Adds a message to `out`: its tag, when it has one, its length and what `write` adds.
pub(crate) fn message(out: &mut Vec<u8>, tag: Option<u8>, write: impl FnOnce(&mut Vec<u8>)) {
    out.extend(tag);
    let start = out.len();
    out.extend_from_slice(&[0; 4]);
    write(out);
    let length = u32::try_from(out.len() - start).unwrap_or(u32::MAX);
    out[start..start + 4].copy_from_slice(&length.to_be_bytes());
}

/// Adds a text and its zero.
pub(crate) fn text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.push(0);
}

/// Adds a value with its length, or `NULL`.
pub(crate) fn value(out: &mut Vec<u8>, value: Option<&[u8]>) {
    match value {
        None => out.extend_from_slice(&[0xFF; 4]),
        Some(bytes) => {
            out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_be_bytes());
            out.extend_from_slice(bytes);
        }
    }
}
