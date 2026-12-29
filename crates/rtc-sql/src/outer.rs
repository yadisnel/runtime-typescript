//! The tables of a query whose columns can be `NULL` whatever they declare: those that an outer join may not find.

use crate::words::{name_in, words};

/// The words that can go after the table of a join, so they are not another name of it.
const AFTER_TABLE: [&str; 3] = ["on", "using", "natural"];

/// The tables that an outer join may leave without a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outer {
    /// Their names, in small letters.
    tables: Vec<String>,
    /// Whether it may be any of them.
    is_any: bool,
}

impl Outer {
    /// Those of a query.
    #[must_use]
    pub fn of(query: &str) -> Self {
        let words = words(query);
        let is = |at: usize, word: &str| words.get(at).is_some_and(|other| other.eq_ignore_ascii_case(word));
        let mut out = Self::default();
        for at in (0..words.len()).filter(|at| is(*at, "join")) {
            let side = if at > 0 && is(at - 1, "outer") { at.saturating_sub(2) } else { at.saturating_sub(1) };
            // The table before a `right join` may have any place before it.
            out.is_any |= is(side, "right") || is(side, "full");
            if is(side, "left") {
                match table_at(&words, at + 1) {
                    Some(table) => out.tables.push(table),
                    None => out.is_any = true,
                }
            }
        }
        out
    }

    /// Whether the columns of `table` can be `NULL` because of a join.
    #[must_use]
    pub fn has(&self, table: &str) -> bool {
        self.is_any || self.tables.iter().any(|other| *other == table.to_lowercase())
    }
}

/// The name of the table that starts at a word, with or without that of its schema; none for a query between brackets.
fn table_at(words: &[&str], at: usize) -> Option<String> {
    let first = words.get(at).filter(|word| **word != "(")?;
    let is_schema = words.get(at + 1) == Some(&".");
    let table = if is_schema { words.get(at + 2)? } else { first };
    (!AFTER_TABLE.contains(&table.to_lowercase().as_str())).then(|| name_in(table).to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::Outer;

    #[test]
    fn the_table_after_a_left_join_may_have_no_row() {
        let outer =
            Outer::of("select * from users u LEFT outer JOIN \"Posts\" p on p.user = u.id join main.tags on true");
        assert!(outer.has("posts") && !outer.has("users") && !outer.has("tags"));
        let outer = Outer::of("select * from a left join main.b using (id)");
        assert!(outer.has("B") && !outer.has("a"));
    }

    #[test]
    fn the_others_may_leave_any_table_without_a_row() {
        for join in ["right join b on true", "full outer join b on true", "left join (select 1) on true"] {
            assert!(Outer::of(&format!("select * from a {join}")).has("a"), "{join}");
        }
        assert!(!Outer::of("select 'left join a' from a join b on true -- left join a").has("a"));
    }
}
