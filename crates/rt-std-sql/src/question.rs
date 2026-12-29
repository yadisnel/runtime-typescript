//! What the program asks a database for, and what it gets.

/// How many rows a cursor reads at once.
pub(crate) const BATCH: usize = 256;

/// A query of the program.
#[derive(Debug, Default)]
pub struct Question {
    /// The text.
    pub text: String,
    /// The parameters, as `packed` has them.
    pub values: Vec<u8>,
    /// The fields of the row type, as `packed` has them. Without any, nobody wants the rows.
    pub fields: String,
}

/// What a query gave.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// How many rows it changed.
    pub affected: i64,
    /// The identifier of the first new row.
    pub last_id: Option<i64>,
    /// How many rows it has.
    pub count: i64,
    /// The rows, as `packed` has them.
    pub rows: Vec<u8>,
}
