//! The packets of the protocol, and the numbers and the texts in them.

use std::fmt;
use std::ops::Range;

use crate::mysql::types::kind;
use crate::row::Row;

/// The longest part of a packet. One of this length goes on in the next one.
const LONGEST_PART: usize = 0xFF_FFFF;
/// The longest packet of a server, which `max_allowed_packet` has as its limit.
const LONGEST: usize = 1 << 30;

/// Bytes that are not of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the server sent bytes that are not of the protocol of MySQL")
    }
}

impl std::error::Error for Malformed {}

/// An error of the server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerError {
    /// Its number.
    pub number: u16,
    /// The `SQLSTATE`, or `HY000` when the server gives none.
    pub code: String,
    /// The text for a person.
    pub message: String,
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}, {})", self.message, self.number, self.code)
    }
}

impl std::error::Error for ServerError {}

/// What the type of a column says of its texts. The protocol has them as `char`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Values {
    /// Any of them.
    #[default]
    Any,
    /// One of a list.
    Enum,
    /// Some of a list.
    Set,
}

/// A column of a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// The table that it comes from, or nothing.
    pub table: String,
    /// The number of its type.
    pub kind: u8,
    /// How many bytes its values have at most, or how many digits the type says.
    pub length: u32,
    /// Whether it can be `NULL`.
    pub is_nullable: bool,
    /// What the type says of its values.
    pub values: Values,
    /// Whether it has no negative numbers.
    pub is_unsigned: bool,
    /// Whether its texts are bytes.
    pub is_binary: bool,
}

/// What ends a result, or answers a statement without one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Finish {
    /// How many rows it changed.
    pub rows: u64,
    /// The number that `AUTO_INCREMENT` gave to the first new row, or 0.
    pub last_id: u64,
    /// The state of the connection.
    pub status: u16,
}

/// What is left of a packet.
pub(crate) struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], Malformed> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Malformed)?;
        self.0 = rest;
        Ok(taken)
    }

    /// A number of `count` bytes, from the smallest one.
    pub fn number(&mut self, count: usize) -> Result<u64, Malformed> {
        Ok(self.take(count)?.iter().rev().fold(0, |value, byte| value << 8 | u64::from(*byte)))
    }

    pub fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Malformed> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(Malformed)?;
        self.0 = rest;
        Ok(u16::from_le_bytes(*taken))
    }

    pub fn u32(&mut self) -> Result<u32, Malformed> {
        let (taken, rest) = self.0.split_first_chunk().ok_or(Malformed)?;
        self.0 = rest;
        Ok(u32::from_le_bytes(*taken))
    }

    /// A number whose first byte says how many it has.
    pub fn length(&mut self) -> Result<u64, Malformed> {
        match self.u8()? {
            0xFC => self.number(2),
            0xFD => self.number(3),
            0xFE => self.number(8),
            0xFB | 0xFF => Err(Malformed),
            small => Ok(small.into()),
        }
    }

    /// Bytes after their length.
    pub fn bytes(&mut self) -> Result<&'a [u8], Malformed> {
        let length = usize::try_from(self.length()?).map_err(|_| Malformed)?;
        self.take(length)
    }

    fn text(&mut self) -> Result<String, Malformed> {
        Ok(String::from_utf8_lossy(self.bytes()?).into_owned())
    }

    /// The bytes before a zero, or all of them when there is none.
    pub fn until_zero(&mut self) -> &'a [u8] {
        let end = self.0.iter().position(|byte| *byte == 0).unwrap_or(self.0.len());
        let text = &self.0[..end];
        self.0 = self.0.get(end + 1..).unwrap_or_default();
        text
    }
}

/// Reads an error, without its first byte.
pub(crate) fn read_error(body: &[u8]) -> Result<Box<ServerError>, Malformed> {
    let mut body = Reader(body);
    let number = body.u16()?;
    // A server that does not take the connection sends the error of before the version 4.1, without the state.
    let (code, message) = match body.0.strip_prefix(b"#").and_then(|rest| rest.split_at_checked(5)) {
        Some((code, message)) => (String::from_utf8_lossy(code).into_owned(), message),
        None => ("HY000".to_owned(), body.0),
    };
    Ok(Box::new(ServerError { number, code, message: String::from_utf8_lossy(message).into_owned() }))
}

/// Reads the end of a result, without its first byte.
pub(crate) fn read_finish(body: &[u8]) -> Result<Finish, Malformed> {
    let mut body = Reader(body);
    Ok(Finish { rows: body.length()?, last_id: body.length()?, status: body.u16()? })
}

/// The number of the character set of bytes.
const BINARY: u16 = 63;
const NOT_NULL: u16 = 1;
const UNSIGNED: u16 = 32;
const ENUM: u16 = 256;
const SET: u16 = 2048;

pub(crate) fn read_column(body: &[u8]) -> Result<Column, Malformed> {
    let mut body = Reader(body);
    // The catalog and the schema, and the name of the table in the query.
    for _ in 0..3 {
        body.bytes()?;
    }
    let (table, name) = (body.text()?, body.text()?);
    body.bytes()?;
    if body.length()? != 12 {
        return Err(Malformed);
    }
    let charset = body.u16()?;
    let length = body.u32()?;
    let (kind, flags) = (body.u8()?, body.u16()?);
    let values = match flags & (ENUM | SET) {
        0 => Values::Any,
        SET => Values::Set,
        _ => Values::Enum,
    };
    Ok(Column {
        name,
        table,
        kind,
        length,
        is_nullable: flags & NOT_NULL == 0,
        values,
        is_unsigned: flags & UNSIGNED != 0,
        is_binary: charset == BINARY,
    })
}

/// Reads a row of a prepared statement: which values are `NULL`, and the others one after another.
pub(crate) fn read_row(bytes: Vec<u8>, columns: &[Column]) -> Result<Row, Malformed> {
    let mut body = Reader(bytes.get(1..).ok_or(Malformed)?);
    let nulls = body.take((columns.len() + 9) / 8)?;
    let mut places: Vec<Option<Range<usize>>> = Vec::with_capacity(columns.len());
    for (at, column) in columns.iter().enumerate() {
        if nulls[(at + 2) / 8] >> ((at + 2) % 8) & 1 == 1 {
            places.push(None);
            continue;
        }
        let length = match column.kind {
            kind::TINY => 1,
            kind::SHORT | kind::YEAR => 2,
            kind::LONG | kind::INT24 | kind::FLOAT => 4,
            kind::LONGLONG | kind::DOUBLE => 8,
            _ => usize::try_from(body.length()?).map_err(|_| Malformed)?,
        };
        let start = bytes.len() - body.0.len();
        body.take(length)?;
        places.push(Some(start..start + length));
    }
    if !body.0.is_empty() {
        return Err(Malformed);
    }
    Ok(Row::new(bytes, places))
}

/// The bytes that came, and the packets in them.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Where the next part starts.
    start: usize,
    /// The parts of the packet that has not ended.
    packet: Vec<u8>,
    /// The number of the next part.
    pub sequence: u8,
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

    /// The next packet, or `None` when it has not come whole.
    ///
    /// # Errors
    ///
    /// [`Malformed`]. Nothing of what comes after makes sense then.
    pub fn next_packet(&mut self) -> Result<Option<Vec<u8>>, Malformed> {
        loop {
            let Some((head, rest)) = self.buffer[self.start..].split_first_chunk::<4>() else { return Ok(None) };
            let [a, b, c, number] = *head;
            let length = usize::from(a) | usize::from(b) << 8 | usize::from(c) << 16;
            if number != self.sequence || self.packet.len() + length > LONGEST {
                return Err(Malformed);
            }
            let Some(part) = rest.get(..length) else { return Ok(None) };
            self.packet.extend_from_slice(part);
            self.start += length + 4;
            self.sequence = self.sequence.wrapping_add(1);
            if length < LONGEST_PART {
                return Ok(Some(std::mem::take(&mut self.packet)));
            }
        }
    }

    /// Takes the next packet with the number that it has.
    pub(crate) fn accept_any_number(&mut self) {
        if let Some(number) = self.buffer.get(self.start + 3) {
            self.sequence = *number;
        }
    }

    /// Adds a packet to `out`, in as many parts as it needs.
    pub fn write(&mut self, body: &[u8], out: &mut Vec<u8>) {
        let mut rest = body;
        loop {
            let (part, after) = rest.split_at(rest.len().min(LONGEST_PART));
            let length = u32::try_from(part.len()).unwrap_or(u32::MAX).to_le_bytes();
            out.extend_from_slice(&length[..3]);
            out.push(self.sequence);
            out.extend_from_slice(part);
            self.sequence = self.sequence.wrapping_add(1);
            // A packet that ends with a whole part has an empty one after it.
            if part.len() < LONGEST_PART {
                return;
            }
            rest = after;
        }
    }
}

/// Adds bytes after their length.
pub(crate) fn bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    let length = bytes.len() as u64;
    let number = length.to_le_bytes();
    match length {
        0..=250 => out.push(number[0]),
        251..=0xFFFF => {
            out.push(0xFC);
            out.extend_from_slice(&number[..2]);
        }
        0x1_0000..=0xFF_FFFF => {
            out.push(0xFD);
            out.extend_from_slice(&number[..3]);
        }
        _ => {
            out.push(0xFE);
            out.extend_from_slice(&number);
        }
    }
    out.extend_from_slice(bytes);
}
