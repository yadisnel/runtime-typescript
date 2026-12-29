//! A database of nobody, with the tables of the migrations of a project, that says what each query is (FR-012).

use std::fmt;

use crate::diff::Schema;
use crate::records::Record;

/// Why a database refuses a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// What it says.
    pub message: String,
    /// The byte of the text where it is.
    pub offset: Option<usize>,
    /// Whether it is for a table or a column that there is not.
    pub is_unknown: bool,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// A column of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableColumn {
    /// Its name.
    pub name: String,
    /// The name of its type in the database.
    pub kind: String,
    /// Whether it can be `NULL`.
    pub is_nullable: bool,
}

/// A table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// Its name.
    pub name: String,
    /// Its columns, in their order.
    pub columns: Vec<TableColumn>,
}

/// The database.
pub trait Scratch {
    /// Runs the statements of a migration.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn migrate(&mut self, text: &str) -> Result<(), Refused>;
    /// What the database says of a query, which does not run.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn describe(&mut self, text: &str) -> Result<Record, Refused>;
    /// The tables, in the order of their names.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn tables(&mut self) -> Result<Vec<Table>, Refused>;
    /// Everything that the migrations made.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn schema(&mut self) -> Result<Schema, Refused>;
}
