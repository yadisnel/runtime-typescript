//! How values go between `std/sql/` and the drivers: a byte that says what it is and its contents, with the integers in
//! little endian, and texts and bytes after their length in 32 bits. A row is the values of its fields one after
//! another, and the types of the fields are lines, as `?[]i32 scores`.

use std::rc::Rc;

use crate::decode::{Field, Kind};
use crate::value::Value;

mod tag {
    pub const NULL: u8 = 0;
    pub const BOOL: u8 = 1;
    pub const INT: u8 = 2;
    pub const FLOAT: u8 = 3;
    pub const DECIMAL: u8 = 4;
    pub const TEXT: u8 = 5;
    pub const BYTES: u8 = 6;
    pub const TIMESTAMP: u8 = 7;
    pub const DATE_TIME: u8 = 8;
    pub const DATE: u8 = 9;
    pub const TIME: u8 = 10;
    pub const JSON: u8 = 11;
    pub const ARRAY: u8 = 12;
}

/// How deep a list may be in others.
const MOST_LEVELS: usize = 16;

/// Bytes or a line that `std/sql/` did not write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// Adds the length of a content of `length` bytes or elements. No message of the databases has 4 GiB.
fn put_length(length: usize, out: &mut Vec<u8>) {
    out.extend_from_slice(&u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes());
}

/// Adds a value.
pub fn put(value: &Value, out: &mut Vec<u8>) {
    let (tag, long) = match value {
        Value::Null => (tag::NULL, None),
        Value::Bool(value) => return out.extend([tag::BOOL, u8::from(*value)]),
        Value::Int(value) => (tag::INT, Some(*value)),
        Value::Float(value) => (tag::FLOAT, Some(i64::from_le_bytes(value.to_le_bytes()))),
        Value::Timestamp(micros) => (tag::TIMESTAMP, Some(*micros)),
        Value::DateTime(micros) => (tag::DATE_TIME, Some(*micros)),
        Value::Date(days) => (tag::DATE, Some((*days).into())),
        Value::Time(micros) => (tag::TIME, Some(*micros)),
        Value::Decimal(text) => return put_bytes(tag::DECIMAL, text.as_bytes(), out),
        Value::Text(text) => return put_bytes(tag::TEXT, text.as_bytes(), out),
        Value::Json(text) => return put_bytes(tag::JSON, text.as_bytes(), out),
        Value::Bytes(bytes) => return put_bytes(tag::BYTES, bytes, out),
        Value::Array(items) => {
            out.push(tag::ARRAY);
            put_length(items.len(), out);
            return items.iter().for_each(|item| put(item, out));
        }
    };
    out.push(tag);
    out.extend(long.into_iter().flat_map(i64::to_le_bytes));
}

fn put_bytes(tag: u8, bytes: &[u8], out: &mut Vec<u8>) {
    out.push(tag);
    put_length(bytes.len(), out);
    out.extend_from_slice(bytes);
}

/// The values of `bytes`, up to their end.
///
/// # Errors
///
/// [`Malformed`]
pub fn values(mut bytes: &[u8]) -> Result<Vec<Value>, Malformed> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        out.push(take(&mut bytes, MOST_LEVELS)?);
    }
    Ok(out)
}

fn take_bytes<'a>(from: &mut &'a [u8], length: usize) -> Result<&'a [u8], Malformed> {
    let (taken, rest) = from.split_at_checked(length).ok_or(Malformed)?;
    *from = rest;
    Ok(taken)
}

fn take_length(from: &mut &[u8]) -> Result<usize, Malformed> {
    let length = take_bytes(from, 4)?.try_into().map_err(|_| Malformed)?;
    usize::try_from(u32::from_le_bytes(length)).map_err(|_| Malformed)
}

fn take_text(from: &mut &[u8]) -> Result<String, Malformed> {
    let length = take_length(from)?;
    String::from_utf8(take_bytes(from, length)?.to_vec()).map_err(|_| Malformed)
}

fn take(from: &mut &[u8], levels: usize) -> Result<Value, Malformed> {
    let [tag] = *take_bytes(from, 1)? else { return Err(Malformed) };
    Ok(match tag {
        tag::NULL => Value::Null,
        tag::BOOL => Value::Bool(take_bytes(from, 1)? != [0]),
        tag::DECIMAL => Value::Decimal(take_text(from)?),
        tag::TEXT => Value::Text(take_text(from)?),
        tag::JSON => Value::Json(take_text(from)?),
        tag::BYTES => {
            let length = take_length(from)?;
            Value::Bytes(take_bytes(from, length)?.to_vec())
        }
        tag::ARRAY => {
            let levels = levels.checked_sub(1).ok_or(Malformed)?;
            let length = take_length(from)?;
            Value::Array((0..length).map(|_| take(from, levels)).collect::<Result<_, _>>()?)
        }
        _ => {
            let long = i64::from_le_bytes(take_bytes(from, 8)?.try_into().map_err(|_| Malformed)?);
            match tag {
                tag::INT => Value::Int(long),
                tag::FLOAT => Value::Float(f64::from_le_bytes(long.to_le_bytes())),
                tag::TIMESTAMP => Value::Timestamp(long),
                tag::DATE_TIME => Value::DateTime(long),
                tag::DATE => Value::Date(i32::try_from(long).map_err(|_| Malformed)?),
                tag::TIME => Value::Time(long),
                _ => return Err(Malformed),
            }
        }
    })
}

/// The fields of a row type, one per line: its type and its name.
///
/// # Errors
///
/// [`Malformed`]
pub fn fields(text: &str) -> Result<Rc<[Field]>, Malformed> {
    let line = |line: &str| {
        let (kind, name) = line.split_once(' ').ok_or(Malformed)?;
        Ok(Field { name: name.to_owned(), kind: kind_of(kind)? })
    };
    text.split('\n').filter(|line| !line.is_empty()).map(line).collect()
}

fn kind_of(name: &str) -> Result<Kind, Malformed> {
    if let Some(kind) = name.strip_prefix('?') {
        return Ok(Kind::Nullable(Box::new(kind_of(kind)?)));
    }
    if let Some(kind) = name.strip_prefix("[]") {
        return Ok(Kind::Array(Box::new(kind_of(kind)?)));
    }
    Ok(match name {
        "boolean" => Kind::Boolean,
        "i32" => Kind::I32,
        "i64" => Kind::I64,
        "f64" => Kind::F64,
        "decimal" => Kind::Decimal,
        "bigint" => Kind::BigInt,
        "string" => Kind::String,
        "bytes" | "uint8Array" => Kind::Bytes,
        "timestamp" | "date" => Kind::Timestamp,
        "plainDate" => Kind::PlainDate,
        "plainTime" => Kind::PlainTime,
        "plainDateTime" => Kind::PlainDateTime,
        "object" => Kind::Json,
        _ => return Err(Malformed),
    })
}
