//! The binary format of `COPY`.

use crate::postgres::types::{binary, decode};
use crate::postgres::wire::value;
use crate::value::{Mismatch, Value};

const SIGNATURE: &[u8; 11] = b"PGCOPY\n\xff\r\n\0";
/// A bit of the flags from here on is one that a reader has to know.
const CRITICAL: u32 = 0xFFFF_0000;

/// What goes before the rows.
#[must_use]
pub fn header() -> Vec<u8> {
    [SIGNATURE.as_slice(), &[0; 8]].concat()
}

/// What goes after the rows.
#[must_use]
pub fn trailer() -> Vec<u8> {
    vec![0xFF; 2]
}

/// Adds a row whose columns have these types.
///
/// # Errors
///
/// [`Mismatch`], and `out` is as it was.
pub fn write_row(row: &[Value], kinds: &[u32], out: &mut Vec<u8>) -> Result<(), Mismatch> {
    if row.len() != kinds.len() {
        return Err(Mismatch);
    }
    let start = out.len();
    out.extend_from_slice(&u16::try_from(row.len()).map_err(|_| Mismatch)?.to_be_bytes());
    for (item, kind) in row.iter().zip(kinds) {
        let bytes = match item {
            Value::Null => Some(None),
            // There is no text here for the server to read.
            Value::Array(_) => super::types::encode(item, *kind).ok().map(|encoded| encoded.bytes),
            item => binary(item, *kind).map(Some),
        };
        let Some(bytes) = bytes else {
            out.truncate(start);
            return Err(Mismatch);
        };
        value(out, bytes.as_deref());
    }
    Ok(())
}

/// The rows of the data that comes. A server sends each one in its message, and this reads them in pieces of any length.
#[derive(Debug, Default)]
pub struct Rows {
    buffer: Vec<u8>,
    has_header: bool,
    has_ended: bool,
}

impl Rows {
    /// Adds the data that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Whether the rows ended as they should.
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.has_ended
    }

    /// The next row, or `None` when it has not come whole or there are no more.
    ///
    /// # Errors
    ///
    /// [`Mismatch`].
    pub fn next_row(&mut self, kinds: &[u32]) -> Result<Option<Vec<Value>>, Mismatch> {
        if !self.has_header {
            let Some((head, _)) = self.buffer.split_first_chunk::<19>() else { return Ok(None) };
            let number = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
            // No server sends an extension of the header.
            if !head.starts_with(SIGNATURE) || number(11) & CRITICAL != 0 || number(15) != 0 {
                return Err(Mismatch);
            }
            self.buffer.drain(..19);
            self.has_header = true;
        }
        let Some((count, mut rest)) = self.buffer.split_first_chunk::<2>() else { return Ok(None) };
        let count = i16::from_be_bytes(*count);
        if self.has_ended {
            return Err(Mismatch);
        }
        if count == -1 {
            self.buffer.drain(..2);
            self.has_ended = true;
            return if self.buffer.is_empty() { Ok(None) } else { Err(Mismatch) };
        }
        if usize::try_from(count) != Ok(kinds.len()) {
            return Err(Mismatch);
        }
        let mut row = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let Some((length, after)) = rest.split_first_chunk::<4>() else { return Ok(None) };
            let length = u32::from_be_bytes(*length);
            if length == u32::MAX {
                row.push(Value::Null);
                rest = after;
                continue;
            }
            let Some((bytes, after)) = after.split_at_checked(length as usize) else { return Ok(None) };
            row.push(decode(Some(bytes), *kind)?);
            rest = after;
        }
        let read = self.buffer.len() - rest.len();
        self.buffer.drain(..read);
        Ok(Some(row))
    }
}
