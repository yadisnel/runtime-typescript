//! The values that go to a database and come from it.

use std::fmt;

/// A value, in the types of `contracts/type-mapping.md`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `NULL`.
    Null,
    /// A boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A floating number.
    Float(f64),
    /// A decimal number, as a person writes it.
    Decimal(String),
    /// A text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
    /// A moment, in microseconds since 1970 in UTC.
    Timestamp(i64),
    /// A date and a time without a zone, in microseconds since 1970 on its clock.
    DateTime(i64),
    /// A date, in days since 1970.
    Date(i32),
    /// A time of the day, in microseconds.
    Time(i64),
    /// A text of JSON.
    Json(String),
    /// A list.
    Array(Vec<Value>),
}

/// A value that does not go into the type that the server wants, or bytes that are not of their type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mismatch;

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the value is not of the type of the database")
    }
}

impl std::error::Error for Mismatch {}

/// The year, the month and the day of a day counted from 1970-01-01.
pub(crate) fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let (year, month, day) = rt_x509::time::civil_from_days(days);
    (year, u8::try_from(month).unwrap_or_default(), u8::try_from(day).unwrap_or_default())
}

/// The day of a date counted from 1970-01-01, or `None` for a date that the calendar does not have.
pub(crate) fn days_from_civil(year: i64, month: u8, day: u8) -> Option<i64> {
    let days = rt_x509::time::days_from_civil(year, month.into(), day.into());
    (civil_from_days(days) == (year, month, day)).then_some(days)
}

/// The same integer as a floating number, when there is one.
pub(crate) fn exact(value: i64) -> Option<f64> {
    if value.unsigned_abs() > 1 << 53 {
        return None;
    }
    let (high, low) = (i32::try_from(value >> 32).ok()?, u32::try_from(value & 0xFFFF_FFFF).ok()?);
    Some(f64::from(high) * 4_294_967_296.0 + f64::from(low))
}
