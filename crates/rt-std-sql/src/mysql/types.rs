//! The values in the binary format of the prepared statements.

use crate::lists;
use crate::mysql::wire::{Column, Reader, Values, bytes};
use crate::value::{Mismatch, Value, civil_from_days, days_from_civil};

/// The numbers of the types, from `field_types.h`.
pub mod kind {
    /// `tinyint`
    pub const TINY: u8 = 1;
    /// `smallint`
    pub const SHORT: u8 = 2;
    /// `int`
    pub const LONG: u8 = 3;
    /// `float`
    pub const FLOAT: u8 = 4;
    /// `double`
    pub const DOUBLE: u8 = 5;
    /// `NULL`
    pub const NULL: u8 = 6;
    /// `timestamp`
    pub const TIMESTAMP: u8 = 7;
    /// `bigint`
    pub const LONGLONG: u8 = 8;
    /// `mediumint`
    pub const INT24: u8 = 9;
    /// `date`
    pub const DATE: u8 = 10;
    /// `time`
    pub const TIME: u8 = 11;
    /// `datetime`
    pub const DATETIME: u8 = 12;
    /// `year`
    pub const YEAR: u8 = 13;
    /// `bit`
    pub const BIT: u8 = 16;
    /// `json`
    pub const JSON: u8 = 245;
    /// `decimal`
    pub const NEWDECIMAL: u8 = 246;
    /// `blob` and `text`
    pub const BLOB: u8 = 252;
    /// `varchar`
    pub const VAR_STRING: u8 = 253;
    /// `char`
    pub const STRING: u8 = 254;
    /// `geometry`
    pub const GEOMETRY: u8 = 255;
}

const DAY_MICROS: i64 = 86_400_000_000;
const SECOND: i64 = 1_000_000;

/// Writes a value after its type, or nothing for `NULL`. The server turns it into the type of the column.
///
/// # Errors
///
/// [`Mismatch`] for a date that the server does not have, and for a list with one.
pub fn encode(value: &Value, out: &mut Vec<u8>) -> Result<u8, Mismatch> {
    Ok(match value {
        Value::Null => kind::NULL,
        Value::Bool(value) => {
            out.push(u8::from(*value));
            kind::TINY
        }
        Value::Int(value) => {
            out.extend_from_slice(&value.to_le_bytes());
            kind::LONGLONG
        }
        // The server has no infinity and no `NaN`, and it would keep another number in their place.
        Value::Float(value) if value.is_finite() => {
            out.extend_from_slice(&value.to_le_bytes());
            kind::DOUBLE
        }
        Value::Decimal(text) => {
            bytes(out, text.as_bytes());
            kind::NEWDECIMAL
        }
        Value::Text(text) | Value::Json(text) => {
            bytes(out, text.as_bytes());
            kind::VAR_STRING
        }
        Value::Bytes(content) => {
            bytes(out, content);
            kind::BLOB
        }
        // The connection has its clock in UTC.
        Value::Timestamp(micros) | Value::DateTime(micros) => {
            out.push(11);
            date(micros.div_euclid(DAY_MICROS), out)?;
            clock(micros.rem_euclid(DAY_MICROS), out)?;
            kind::DATETIME
        }
        Value::Date(days) => {
            out.push(4);
            date((*days).into(), out)?;
            kind::DATE
        }
        Value::Time(micros) if (0..DAY_MICROS).contains(micros) => {
            // It is not negative, and it has no days.
            out.extend_from_slice(&[12, 0, 0, 0, 0, 0]);
            clock(*micros, out)?;
            kind::TIME
        }
        Value::Array(items) => {
            bytes(out, lists::text_of(items)?.as_bytes());
            kind::VAR_STRING
        }
        Value::Float(_) | Value::Time(_) => return Err(Mismatch),
    })
}

fn date(days: i64, out: &mut Vec<u8>) -> Result<(), Mismatch> {
    let (year, month, day) = civil_from_days(days);
    let year = u16::try_from(year).ok().filter(|year| *year <= 9999).ok_or(Mismatch)?;
    out.extend_from_slice(&year.to_le_bytes());
    out.extend([month, day]);
    Ok(())
}

fn clock(micros: i64, out: &mut Vec<u8>) -> Result<(), Mismatch> {
    let seconds = micros / SECOND;
    for part in [seconds / 3600, seconds / 60 % 60, seconds % 60] {
        out.push(u8::try_from(part).map_err(|_| Mismatch)?);
    }
    out.extend_from_slice(&u32::try_from(micros % SECOND).map_err(|_| Mismatch)?.to_le_bytes());
    Ok(())
}

/// Reads a value of a column.
///
/// # Errors
///
/// [`Mismatch`].
pub fn decode(bytes: Option<&[u8]>, column: &Column) -> Result<Value, Mismatch> {
    let Some(bytes) = bytes else { return Ok(Value::Null) };
    Ok(match column.kind {
        kind::TINY | kind::SHORT | kind::LONG | kind::INT24 | kind::LONGLONG | kind::YEAR => {
            integer(bytes, column.is_unsigned)?
        }
        kind::FLOAT => Value::Float(f32::from_le_bytes(bytes.try_into().map_err(|_| Mismatch)?).into()),
        kind::DOUBLE => Value::Float(f64::from_le_bytes(bytes.try_into().map_err(|_| Mismatch)?)),
        kind::NEWDECIMAL => Value::Decimal(text(bytes)?),
        kind::DATE | kind::DATETIME | kind::TIMESTAMP => moment(bytes, column.kind).ok_or(Mismatch)?,
        kind::TIME => time(bytes).ok_or(Mismatch)?,
        kind::JSON => Value::Json(text(bytes)?),
        kind::BIT | kind::GEOMETRY => Value::Bytes(bytes.to_vec()),
        _ if column.is_binary => Value::Bytes(bytes.to_vec()),
        _ => Value::Text(text(bytes)?),
    })
}

fn text(bytes: &[u8]) -> Result<String, Mismatch> {
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| Mismatch)
}

fn integer(bytes: &[u8], is_unsigned: bool) -> Result<Value, Mismatch> {
    let last = *bytes.last().ok_or(Mismatch)?;
    let fill = if !is_unsigned && last >= 0x80 { 0xFF } else { 0 };
    let mut whole = [fill; 8];
    whole.get_mut(..bytes.len()).ok_or(Mismatch)?.copy_from_slice(bytes);
    let value = i64::from_le_bytes(whole);
    // The largest numbers without a sign are in no integer of `rt`.
    Ok(if is_unsigned && value < 0 { Value::Decimal(value.cast_unsigned().to_string()) } else { Value::Int(value) })
}

/// A clock of the server: its hours, its minutes, its seconds and its microseconds, or less.
fn read_clock(rest: &mut Reader<'_>) -> Option<(u8, u8, u8, u32)> {
    let parts = (rest.u8().ok()?, rest.u8().ok()?, rest.u8().ok()?);
    let micros = if rest.0.is_empty() { 0 } else { rest.u32().ok()? };
    let is_right = parts.0 < 24 && parts.1 < 60 && parts.2 < 60 && micros < 1_000_000 && rest.0.is_empty();
    is_right.then_some((parts.0, parts.1, parts.2, micros))
}

fn micros((hour, minute, second, micros): (u8, u8, u8, u32)) -> i64 {
    ((i64::from(hour) * 60 + i64::from(minute)) * 60 + i64::from(second)) * SECOND + i64::from(micros)
}

fn moment(bytes: &[u8], kind: u8) -> Option<Value> {
    let mut rest = Reader(bytes);
    let (year, month, day) = match bytes {
        [] => (0, 0, 0),
        _ => (rest.u16().ok()?, rest.u8().ok()?, rest.u8().ok()?),
    };
    let clock = if rest.0.is_empty() { (0, 0, 0, 0) } else { read_clock(&mut rest)? };
    if kind == kind::DATE && clock != (0, 0, 0, 0) {
        return None;
    }
    let days = days_from_civil(year.into(), month, day);
    let Some(days) = days else {
        // `0000-00-00` and `2026-02-00` are dates of the server and of nobody else.
        let is_known = year <= 9999 && month <= 12 && day <= 31;
        let date = format!("{year:04}-{month:02}-{day:02}");
        let text = if kind == kind::DATE { date } else { format!("{date} {}", clock_text(clock.0.into(), clock)) };
        return is_known.then_some(Value::Text(text));
    };
    if kind == kind::DATE {
        return Some(Value::Date(i32::try_from(days).ok()?));
    }
    let micros = days * DAY_MICROS + micros(clock);
    Some(if kind == kind::DATETIME { Value::DateTime(micros) } else { Value::Timestamp(micros) })
}

fn clock_text(hours: u64, (_, minute, second, micros): (u8, u8, u8, u32)) -> String {
    let short = format!("{hours:02}:{minute:02}:{second:02}");
    if micros == 0 { short } else { format!("{short}.{micros:06}") }
}

/// A time of the day, or the text of a time that is of no day: `time` goes from -838 hours to 838.
fn time(bytes: &[u8]) -> Option<Value> {
    if bytes.is_empty() {
        return Some(Value::Time(0));
    }
    let mut rest = Reader(bytes);
    let (is_negative, days) = (rest.u8().ok()? != 0, rest.u32().ok()?);
    let clock = read_clock(&mut rest)?;
    if !is_negative && days == 0 {
        return Some(Value::Time(micros(clock)));
    }
    let hours = u64::from(days) * 24 + u64::from(clock.0);
    Some(Value::Text(format!("{}{}", if is_negative { "-" } else { "" }, clock_text(hours, clock))))
}

/// The name of the type of a column, as the server shows it in `column_type`, without the lengths that say nothing of
/// its values.
#[must_use]
pub fn name_of(column: &Column) -> String {
    let of_bytes = |bytes: &'static str, text: &'static str| if column.is_binary { bytes } else { text };
    let name = match (column.kind, column.values) {
        (_, Values::Enum) => "enum",
        (_, Values::Set) => "set",
        // The values of `boolean` are of this one.
        (kind::TINY, _) if column.length == 1 => "tinyint(1)",
        (kind::TINY, _) => "tinyint",
        (kind::SHORT, _) => "smallint",
        (kind::INT24, _) => "mediumint",
        (kind::LONG, _) => "int",
        (kind::LONGLONG, _) => "bigint",
        (kind::FLOAT, _) => "float",
        (kind::DOUBLE, _) => "double",
        (kind::NEWDECIMAL, _) => "decimal",
        (kind::YEAR, _) => "year",
        (kind::TIMESTAMP, _) => "timestamp",
        (kind::DATETIME, _) => "datetime",
        (kind::DATE, _) => "date",
        (kind::TIME, _) => "time",
        (kind::JSON, _) => "json",
        (kind::BIT, _) => "bit",
        (kind::STRING, _) => of_bytes("binary", "char"),
        (kind::VAR_STRING, _) => of_bytes("varbinary", "varchar"),
        (kind::BLOB, _) => of_bytes("blob", "text"),
        _ => "",
    };
    // A year has no sign, and its name does not say it.
    let is_unsigned = column.is_unsigned && column.kind != kind::YEAR && !name.is_empty();
    if is_unsigned { format!("{name} unsigned") } else { name.to_owned() }
}
