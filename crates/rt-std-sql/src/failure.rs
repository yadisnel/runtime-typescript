//! Why an operation of the program failed, as `std/sql/errors.ts` reads it.

use rt_abi::calls::Answer;

use crate::decode::DecodeError;

/// The codes of `runtime-error-codes.md` that come from here.
pub(crate) mod code {
    pub const CLOSED: &str = "ERR_SQL_CLOSED";
    pub const CONNECTION: &str = "ERR_SQL_CONNECTION";
    pub const DATABASE: &str = "ERR_SQL_DATABASE";
    pub const DECODE: &str = "ERR_SQL_DECODE";
    pub const PARAMETER: &str = "ERR_SQL_PARAMETER";
    pub const QUERY: &str = "ERR_SQL_QUERY";
}

/// `SQLITE_CONSTRAINT`.
const CONSTRAINT: i32 = 19;

/// Why an operation failed. A text that is empty is one that there is not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Failure {
    /// One of `runtime-error-codes.md`.
    pub code: &'static str,
    /// The text for a person, without any value of the query.
    pub message: String,
    /// The code of the database.
    pub sql_state: String,
    /// The constraint that a value breaks.
    pub constraint: String,
    /// What else the database says.
    pub detail: String,
    /// Where in the query, from 1, or 0.
    pub position: i64,
}

impl Failure {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), ..Self::default() }
    }

    /// The connection that is asked for is not open.
    pub(crate) fn closed() -> Self {
        Self::new(code::CLOSED, "the connection is closed")
    }

    /// Values or fields that `std/sql/` did not write as `packed` says.
    pub(crate) fn malformed() -> Self {
        Self::new(code::PARAMETER, "the values of the query are not the ones of its text")
    }

    /// The parameter in a place, from 0, is not a value of the database.
    pub(crate) fn of_parameter(place: usize) -> Self {
        Self::new(code::PARAMETER, format!("the parameter {} is not a value that the database keeps", place + 1))
    }

    /// An error of SQLite with `code`, in the text of `query`.
    pub(crate) fn of_sqlite(code: &'static str, error: &rt_sqlite::Error, query: &str) -> Self {
        // The position counts characters, as that of PostgreSQL.
        let before = error.offset.and_then(|offset| query.get(..offset)).map(|text| text.chars().count() + 1);
        let constraint = if error.primary() == CONSTRAINT { error.message.split_once(": ") } else { None };
        Self {
            code,
            message: error.message.clone(),
            sql_state: error.code.to_string(),
            constraint: constraint.map(|(_, name)| name.to_owned()).unwrap_or_default(),
            detail: String::new(),
            position: before.and_then(|place| i64::try_from(place).ok()).unwrap_or_default(),
        }
    }
}

impl From<DecodeError> for Failure {
    fn from(error: DecodeError) -> Self {
        Self::new(code::DECODE, error.to_string())
    }
}

impl From<Failure> for Answer {
    fn from(failure: Failure) -> Self {
        let texts =
            vec![failure.code.to_owned(), failure.message, failure.sql_state, failure.constraint, failure.detail];
        Self { numbers: vec![failure.position], texts, ..Self::default() }
    }
}
