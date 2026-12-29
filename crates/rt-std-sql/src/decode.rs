//! A row of the database in a row type of the program: each field takes the column of its name.

use std::fmt;
use std::rc::Rc;

use crate::lists;
use crate::value::{Mismatch, Value, exact};

/// The type of a field, with the names of `contracts/type-mapping.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `boolean`
    Boolean,
    /// `i32`
    I32,
    /// `i64`
    I64,
    /// `f64`
    F64,
    /// `decimal`
    Decimal,
    /// `bigint`
    BigInt,
    /// `string`
    String,
    /// `Bytes`
    Bytes,
    /// `Timestamp`
    Timestamp,
    /// `PlainDate`
    PlainDate,
    /// `PlainTime`
    PlainTime,
    /// `PlainDateTime`
    PlainDateTime,
    /// `JsonValue`, and the object types that go as JSON.
    Json,
    /// A list of this type. In a database without lists it comes as JSON.
    Array(Box<Kind>),
    /// This type or `null`.
    Nullable(Box<Kind>),
}

/// A field of a row type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name, which is that of the column.
    pub name: String,
    /// Its type.
    pub kind: Kind,
}

/// Why a column does not go into its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The result has no column of this name.
    Missing,
    /// The result has several.
    Repeated,
    /// It is `NULL`, and the field is not.
    Null,
    /// It is of another type, or it does not fit.
    Mismatch,
}

/// A row that is not of its row type: the error `ERR_SQL_DECODE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError {
    /// The column.
    pub column: String,
    /// What is wrong with it.
    pub reason: Reason,
}

impl DecodeError {
    /// The code of the error.
    pub const CODE: &str = "ERR_SQL_DECODE";
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let column = &self.column;
        match self.reason {
            Reason::Missing => write!(f, "the result has no column {column:?}"),
            Reason::Repeated => write!(f, "the result has several columns {column:?}"),
            Reason::Null => write!(f, "the column {column:?} is null, and its field is not"),
            Reason::Mismatch => write!(f, "the value of the column {column:?} is not of the type of its field"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Which column goes into each field. It is made once per result.
#[derive(Clone, Debug)]
pub struct Plan {
    fields: Rc<[Field]>,
    places: Vec<usize>,
}

impl Plan {
    /// Looks for the column of each field. The other columns count for nothing.
    ///
    /// # Errors
    ///
    /// [`Reason::Missing`] and [`Reason::Repeated`].
    pub fn new(fields: Rc<[Field]>, columns: &[&str]) -> Result<Self, DecodeError> {
        let find = |field: &Field| {
            let mut found = columns.iter().enumerate().filter(|(_, column)| **column == field.name);
            match (found.next(), found.next()) {
                (Some((at, _)), None) => Ok(at),
                (None, _) => Err(field.error(Reason::Missing)),
                _ => Err(field.error(Reason::Repeated)),
            }
        };
        let places = fields.iter().map(find).collect::<Result<_, _>>()?;
        Ok(Self { fields, places })
    }

    /// The values of a row in the order of the fields. `value` reads the column in a place.
    ///
    /// # Errors
    ///
    /// [`Reason::Null`] and [`Reason::Mismatch`].
    pub fn decode(&self, mut value: impl FnMut(usize) -> Result<Value, Mismatch>) -> Result<Vec<Value>, DecodeError> {
        self.decode_as(|at, _| value(at))
    }

    /// The same, where `value` knows the type of the field.
    pub(crate) fn decode_as(
        &self,
        mut value: impl FnMut(usize, &Kind) -> Result<Value, Mismatch>,
    ) -> Result<Vec<Value>, DecodeError> {
        let read = |(field, at): (&Field, &usize)| {
            let value = value(*at, &field.kind).map_err(|_| field.error(Reason::Mismatch))?;
            let is_null = value == Value::Null;
            convert(value, &field.kind).map_err(|_| field.error(if is_null { Reason::Null } else { Reason::Mismatch }))
        };
        self.fields.iter().zip(&self.places).map(read).collect()
    }
}

impl Field {
    fn error(&self, reason: Reason) -> DecodeError {
        DecodeError { column: self.name.clone(), reason }
    }
}

/// A value of the database as one of a type of the program, when it is the same one.
pub(crate) fn convert(value: Value, kind: &Kind) -> Result<Value, Mismatch> {
    Ok(match (kind, value) {
        (Kind::Nullable(_), Value::Null) => Value::Null,
        (Kind::Nullable(kind), value) => convert(value, kind)?,
        // MySQL and SQLite have no other boolean.
        (Kind::Boolean, Value::Int(value @ (0 | 1))) => Value::Bool(value == 1),
        (Kind::I32, Value::Int(value)) if i32::try_from(value).is_ok() => Value::Int(value),
        (Kind::F64, Value::Int(value)) => Value::Float(exact(value).ok_or(Mismatch)?),
        (Kind::Decimal | Kind::BigInt, Value::Int(value)) => Value::Decimal(value.to_string()),
        // `NaN` and the infinities of `numeric` are of no `decimal`.
        (Kind::Decimal, Value::Decimal(text)) if text.ends_with(|c: char| c.is_ascii_digit()) => Value::Decimal(text),
        (Kind::BigInt, Value::Decimal(text))
            if text.trim_start_matches('-').bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            Value::Decimal(text)
        }
        (Kind::Array(kind), Value::Array(items)) => {
            Value::Array(items.into_iter().map(|item| convert(item, kind)).collect::<Result<_, _>>()?)
        }
        (Kind::Array(kind), Value::Json(text) | Value::Text(text)) => lists::read(&text, kind)?,
        // MariaDB and SQLite keep JSON in a text.
        (Kind::Json, Value::Text(text)) => Value::Json(text),
        (Kind::Boolean, value @ Value::Bool(_))
        | (Kind::I64, value @ Value::Int(_))
        | (Kind::F64, value @ Value::Float(_))
        | (Kind::String, value @ Value::Text(_))
        | (Kind::Bytes, value @ Value::Bytes(_))
        | (Kind::Timestamp, value @ Value::Timestamp(_))
        | (Kind::PlainDate, value @ Value::Date(_))
        | (Kind::PlainTime, value @ Value::Time(_))
        | (Kind::PlainDateTime, value @ Value::DateTime(_))
        | (Kind::Json, value @ Value::Json(_)) => value,
        _ => return Err(Mismatch),
    })
}
