//! The text of a query as its database takes it, the same one that `std/sql/fragment.ts` makes when the program runs.

use std::fmt::Write as _;

use crate::kinds::Dialect;

/// A piece of a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// What the program writes.
    Text(String),
    /// A parameter.
    Value,
    /// The name of a table or of a column.
    Name(String),
}

/// The text of the pieces of a query.
#[must_use]
pub fn text_of(pieces: &[Piece], dialect: Dialect) -> String {
    let (mut out, mut values) = (String::new(), 0);
    for piece in pieces {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Value if dialect == Dialect::Postgres => {
                values += 1;
                let _ = write!(out, "${values}");
            }
            Piece::Value => out.push('?'),
            Piece::Name(name) => {
                let quote = if dialect == Dialect::MySql { '`' } else { '"' };
                let _ = write!(out, "{quote}{name}{quote}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Piece, text_of};
    use crate::kinds::Dialect;

    #[test]
    fn each_database_has_its_parameters_and_its_quotes() {
        let text = |text: &str| Piece::Text(text.to_owned());
        let pieces =
            [text("select "), Piece::Name("a".into()), text(" where b = "), Piece::Value, text(" or "), Piece::Value];
        assert_eq!(text_of(&pieces, Dialect::Postgres), "select \"a\" where b = $1 or $2");
        assert_eq!(text_of(&pieces, Dialect::MySql), "select `a` where b = ? or ?");
        assert_eq!(text_of(&pieces, Dialect::Sqlite), "select \"a\" where b = ? or ?");
    }
}
