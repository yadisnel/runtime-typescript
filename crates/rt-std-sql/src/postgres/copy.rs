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

/// The rows of the data that comes. A server sends each one in its message, and this reads them in pieces of any
/// length.
#[derive(Debug, Default)]
pub struct Rows {
    buffer: Vec<u8>,
    /// How many bytes at the start of the buffer are read. They go away when more data comes.
    read: usize,
    /// The columns that came of a row that is not whole.
    row: Option<Vec<Value>>,
    has_header: bool,
    has_ended: bool,
}

impl Rows {
    /// Adds the data that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buffer.drain(..self.read);
        self.read = 0;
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
            self.read = 19;
            self.has_header = true;
        }
        if self.row.is_none() && !self.begins_row(kinds.len())? {
            return Ok(None);
        }
        let row = self.row.get_or_insert_default();
        while let Some(kind) = kinds.get(row.len()) {
            let rest = &self.buffer[self.read..];
            let Some((length, after)) = rest.split_first_chunk::<4>() else { return Ok(None) };
            let length = u32::from_be_bytes(*length);
            if length == u32::MAX {
                row.push(Value::Null);
                self.read += 4;
                continue;
            }
            let length = length as usize;
            let Some(bytes) = after.get(..length) else { return Ok(None) };
            row.push(decode(Some(bytes), *kind)?);
            self.read += 4 + length;
        }
        Ok(self.row.take())
    }

    /// Reads how many columns the next row has, which are `columns`. There is no row when that has not come, or when it
    /// says that the rows end.
    fn begins_row(&mut self, columns: usize) -> Result<bool, Mismatch> {
        let Some((count, rest)) = self.buffer[self.read..].split_first_chunk::<2>() else { return Ok(false) };
        if self.has_ended {
            return Err(Mismatch);
        }
        let count = i16::from_be_bytes(*count);
        if count == -1 {
            let is_last = rest.is_empty();
            self.read += 2;
            self.has_ended = true;
            return if is_last { Ok(false) } else { Err(Mismatch) };
        }
        if usize::try_from(count) != Ok(columns) {
            return Err(Mismatch);
        }
        self.read += 2;
        self.row = Some(Vec::with_capacity(columns));
        Ok(true)
    }
}
