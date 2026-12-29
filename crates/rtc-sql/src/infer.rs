//! The row of a query that does not say its type (FR-014).

use crate::kinds::{Kind, kinds_of};
use crate::records::Record;

/// A field of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its type without `null`.
    pub kind: Kind,
    /// Whether it can be `null`.
    pub is_nullable: bool,
}

/// Why a query needs a type of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The database has a type for this column that is of none of the program, or it says none.
    Kind(String),
    /// Two columns have this name.
    Twice(String),
}

/// The fields of the rows of a query.
///
/// # Errors
///
/// [`Unknown`]
pub fn row(record: &Record) -> Result<Vec<Field>, Unknown> {
    let mut fields: Vec<Field> = Vec::new();
    for column in &record.columns {
        let name = column.name.clone();
        if fields.iter().any(|field| field.name == name) {
            return Err(Unknown::Twice(name));
        }
        let kinds = kinds_of(record.dialect, &column.kind).unwrap_or_default();
        let Some(kind) = kinds.into_iter().next() else { return Err(Unknown::Kind(name)) };
        fields.push(Field { name, kind, is_nullable: column.is_nullable });
    }
    Ok(fields)
}
