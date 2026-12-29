//! What a program says of a query against what its record says (FR-014).

use std::fmt;

use crate::infer::Field;
use crate::kinds::{Dialect, Kind, holds, kinds_of};
use crate::records::Record;

/// Something that the program says and the database does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// `sql::row-mismatch`: the query gives this column, and the row type has no field for it.
    Lacks(String),
    /// `sql::row-mismatch`: the row type has this field, and the query does not give it.
    NoColumn(String),
    /// `sql::row-mismatch`: the query gives two columns with the name of this field.
    Twice(String),
    /// `sql::row-mismatch`: the column can be `NULL`, and the field cannot.
    Null(String),
    /// `sql::row-mismatch`: the field does not hold the values of its column.
    Field {
        /// The field.
        name: String,
        /// Its type.
        kind: Kind,
        /// The type of the column.
        column: String,
    },
    /// `sql::param-type`: the parameter in this place, from 0, is not of the type that the database wants.
    Parameter {
        /// The place.
        at: usize,
        /// The type of the value.
        kind: Kind,
        /// The type of the database.
        wanted: String,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lacks(name) => write!(f, "The row type lacks `{name}`, which the query gives."),
            Self::NoColumn(name) => write!(f, "The query gives no column `{name}`."),
            Self::Twice(name) => write!(f, "The query gives two columns `{name}`."),
            Self::Null(name) => write!(f, "The column `{name}` can be null, and its field cannot."),
            Self::Field { name, kind, column } => {
                write!(f, "The column `{name}` is `{column}`, which a field of type `{kind}` does not hold.")
            }
            Self::Parameter { at, kind, wanted } => {
                write!(f, "The parameter {} is `{kind}`, and the query wants `{wanted}`.", at + 1)
            }
        }
    }
}

/// Compares the fields of the row type with the columns of the query, in the order of the columns and then of the
/// fields.
#[must_use]
pub fn row(record: &Record, fields: &[Field]) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (at, column) in record.columns.iter().enumerate() {
        let name = &column.name;
        if record.columns[..at].iter().any(|before| before.name == *name) {
            problems.push(Problem::Twice(name.clone()));
            continue;
        }
        let Some(field) = fields.iter().find(|field| field.name == *name) else {
            problems.push(Problem::Lacks(name.clone()));
            continue;
        };
        let kinds = kinds_of(record.dialect, &column.kind);
        if kinds.is_some_and(|kinds| !holds(&kinds, &field.kind)) {
            let (kind, column) = (field.kind.clone(), column.kind.clone());
            problems.push(Problem::Field { name: name.clone(), kind, column });
        } else if column.is_nullable && !field.is_nullable {
            problems.push(Problem::Null(name.clone()));
        }
    }
    let is_given = |name: &str| record.columns.iter().any(|column| column.name == name);
    problems.extend(
        fields.iter().filter(|field| !is_given(&field.name)).map(|field| Problem::NoColumn(field.name.clone())),
    );
    problems
}

/// Compares the values of the parameters with the types that the query wants. A value whose type the compiler does not
/// know alone, as `null`, is `None`.
#[must_use]
pub fn parameters(record: &Record, given: &[Option<Kind>]) -> Vec<Problem> {
    let wanted = record.parameters.iter().zip(given).enumerate();
    wanted
        .filter_map(|(at, (wanted, kind))| {
            let kind = kind.clone()?;
            let kinds = kinds_of(record.dialect, wanted)?;
            let is_good = kinds.iter().any(|wanted| goes(record.dialect, &kind, wanted));
            (!is_good).then(|| Problem::Parameter { at, kind, wanted: wanted.clone() })
        })
        .collect()
}

fn is_number(kind: &Kind) -> bool {
    matches!(kind, Kind::I32 | Kind::I64 | Kind::F64 | Kind::Decimal | Kind::BigInt)
}

/// Whether a value of type `kind` goes to a parameter of type `wanted`. A number goes to any type of numbers: the
/// driver refuses one that does not fit.
fn goes(dialect: Dialect, kind: &Kind, wanted: &Kind) -> bool {
    match (kind, wanted) {
        (Kind::Array(kind), Kind::Array(wanted)) => goes(dialect, kind, wanted),
        (Kind::Array(_), wanted) => dialect != Dialect::Postgres && matches!(wanted, Kind::Json | Kind::String),
        (kind, wanted) if is_number(kind) && is_number(wanted) => true,
        (Kind::Boolean, wanted) if dialect != Dialect::Postgres => is_number(wanted) || *wanted == Kind::Boolean,
        // An object goes as its text.
        (Kind::Json, Kind::String) => true,
        (kind, wanted) => kind == wanted,
    }
}
