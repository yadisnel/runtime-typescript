//! The statements that take a database from what its migrations make to what a file of the project says (`rt sql diff`,
//! FR-015). A person reads them before anything runs them. Those of SQLite are here.

pub mod mysql;
pub mod postgres;

use std::fmt::Write as _;

use crate::words::{name_in, quoted_name, words};

/// What the name of the table that takes the place of another one starts with.
const NEW: &str = "rt_new_";
/// What a part of `create table` that is not a column starts with.
const OF_TABLE: [&str; 5] = ["constraint", "primary", "unique", "check", "foreign"];
/// What a column that `alter table` cannot add has.
const NOT_ADDED: [&str; 5] = ["primary", "unique", "generated", "as", "references"];

/// What a database has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Schema {
    /// Of SQLite.
    Sqlite(Vec<Definition>),
    /// Of PostgreSQL.
    Postgres(postgres::Schema),
    /// Of MySQL or MariaDB.
    MySql(Vec<Definition>),
}

impl Schema {
    /// The statements that go before those of [`Self::statements_to`], in a transaction of their own: the new values of the
    /// enums of PostgreSQL.
    #[must_use]
    pub fn values_to(&self, to: &Self) -> String {
        match (self, to) {
            (Self::Postgres(from), Self::Postgres(to)) => postgres::values(from, to),
            _ => String::new(),
        }
    }

    /// The statements that go from here to `to`, of a database of the same kind; none when they are the same.
    #[must_use]
    pub fn statements_to(&self, to: &Self) -> String {
        match (self, to) {
            (Self::Sqlite(from), Self::Sqlite(to)) => statements(from, to),
            (Self::Postgres(from), Self::Postgres(to)) => postgres::statements(from, to),
            (Self::MySql(from), Self::MySql(to)) => mysql::statements(from, to),
            _ => String::new(),
        }
    }
}

/// Something that a statement made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// `table`, `index`, `view`, `trigger` or another kind that its database has.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// The table that it is of.
    pub table: String,
    /// The statement.
    pub text: String,
}

impl Definition {
    /// The one of a row with the kind, the table, the name and the text.
    pub(crate) fn of_row(row: Vec<String>) -> Option<Self> {
        let [kind, table, name, text] = <[String; 4]>::try_from(row).ok()?;
        Some(Self { kind, name, table, text })
    }
}

/// The parts of `create table`.
struct Parts<'t> {
    /// The columns, each with its name.
    columns: Vec<(String, &'t str)>,
    /// The rules of the table.
    rules: Vec<&'t str>,
    /// What goes after the last bracket.
    end: &'t str,
}

/// Whether two statements say the same with other spaces, comments or capital letters. Two texts are different when
/// only their capital letters are.
fn is_same(one: &str, other: &str) -> bool {
    let shown = |text: &str| -> Vec<String> {
        let shown = |word: &str| if word.starts_with('\'') { word.to_owned() } else { name_in(word).to_lowercase() };
        words(text).into_iter().map(shown).collect()
    };
    shown(one) == shown(other)
}

/// The pieces of the text between the brackets of `create table`, and what follows them.
fn pieces(text: &str) -> Option<(Vec<&str>, &str)> {
    let place = |word: &str| word.as_ptr() as usize - text.as_ptr() as usize;
    let (mut depth, mut start, mut out) = (0_usize, None, Vec::new());
    for word in words(text) {
        let at = place(word);
        match word {
            "(" => {
                depth += 1;
                if depth == 1 {
                    start = Some(at + 1);
                }
            }
            ")" if depth == 1 => {
                out.push(text[start?..at].trim());
                return Some((out, text[at + 1..].trim()));
            }
            ")" => depth = depth.checked_sub(1)?,
            "," if depth == 1 => {
                out.push(text[start?..at].trim());
                start = Some(at + 1);
            }
            _ => {}
        }
    }
    None
}

/// The parts of a text of `create table`, where those that are no column start with a word of `of_table`.
fn parts<'t>(text: &'t str, of_table: &[&str]) -> Option<Parts<'t>> {
    let (pieces, end) = pieces(text)?;
    let mut parts = Parts { columns: Vec::new(), rules: Vec::new(), end };
    for piece in pieces {
        let first = *words(piece).first()?;
        if of_table.contains(&first.to_lowercase().as_str()) {
            parts.rules.push(piece);
        } else {
            parts.columns.push((name_in(first), piece));
        }
    }
    Some(parts)
}

fn is_name(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// The columns that `to` adds after those of `from`, when `alter table` can add them all and nothing else changes.
fn added<'t>(from: &Parts<'_>, to: &Parts<'t>) -> Option<Vec<&'t str>> {
    let same = |one: &[&str], other: &[&str]| {
        one.len() == other.len() && one.iter().zip(other).all(|(one, other)| is_same(one, other))
    };
    let (kept, new) = to.columns.split_at_checked(from.columns.len())?;
    let texts = |columns: &[(String, &'t str)]| columns.iter().map(|(_, text)| *text).collect::<Vec<_>>();
    let before: Vec<&str> = from.columns.iter().map(|(_, text)| *text).collect();
    let is_plain = |text: &&str| {
        let words: Vec<String> = words(text).into_iter().map(str::to_lowercase).collect();
        let has = |word: &str| words.iter().any(|other| other == word);
        !NOT_ADDED.iter().any(|word| has(word)) && (!has("not") || has("default")) && !has("(")
    };
    let new = texts(new);
    let is_all =
        same(&before, &texts(kept)) && same(&from.rules, &to.rules) && is_same(from.end, to.end) && !new.is_empty();
    (is_all && new.iter().all(is_plain)).then_some(new)
}

/// A table with the rows of another one, in its place: SQLite changes nothing else of a table.
fn rebuilt(from: &Definition, to: &Definition, out: &mut String) {
    let (Some(old), Some(new)) = (parts(&from.text, &OF_TABLE), parts(&to.text, &OF_TABLE)) else {
        let _ = writeln!(out, "-- The table {} changed, and these statements do not have it.", quoted_name(&to.name));
        return;
    };
    let kept: Vec<String> = new
        .columns
        .iter()
        .filter(|(name, _)| old.columns.iter().any(|(other, _)| is_name(name, other)))
        .map(|(name, _)| quoted_name(name))
        .collect();
    let (table, temporary, kept) = (quoted_name(&to.name), quoted_name(&format!("{NEW}{}", to.name)), kept.join(", "));
    let body = &to.text[to.text.find('(').unwrap_or_default()..];
    let _ = writeln!(out, "-- A new column that is `not null` needs a value here for the rows that there are.");
    let _ = writeln!(out, "-- When another table refers to this one, its rows go away with `on delete cascade`.");
    let _ = writeln!(out, "create table {temporary} {body};");
    if !kept.is_empty() {
        let _ = writeln!(out, "insert into {temporary} ({kept}) select {kept} from {table};");
    }
    let _ = writeln!(out, "drop table {table};");
    let _ = writeln!(out, "alter table {temporary} rename to {table};");
}

/// The text of `statements`, some of which are comments.
fn script(statements: &[String]) -> String {
    let line = |one: &String| if one.starts_with("--") { format!("{one}\n") } else { format!("{one};\n") };
    statements.iter().map(line).collect()
}

/// The statements that go from `from` to `to`; none when they are the same.
#[must_use]
pub fn statements(from: &[Definition], to: &[Definition]) -> String {
    let find = |all: &'_ [Definition], one: &Definition| {
        all.iter().position(|other| other.kind == one.kind && is_name(&other.name, &one.name))
    };
    let is_table = |one: &&Definition| one.kind == "table";
    let mut out = String::new();
    let (mut rebuilds, mut tables) = (Vec::new(), String::new());
    for one in from.iter().filter(is_table).filter(|one| find(to, one).is_none()) {
        rebuilds.push(&one.name);
        let _ = writeln!(tables, "drop table {};", quoted_name(&one.name));
    }
    for one in to.iter().filter(is_table) {
        let Some(old) = find(from, one).map(|at| &from[at]) else {
            let _ = writeln!(tables, "{};", one.text);
            continue;
        };
        if is_same(&old.text, &one.text) {
            continue;
        }
        let change = parts(&old.text, &OF_TABLE).zip(parts(&one.text, &OF_TABLE));
        if let Some(new) = change.as_ref().and_then(|(old, new)| added(old, new)) {
            for column in new {
                let _ = writeln!(tables, "alter table {} add column {column};", quoted_name(&one.name));
            }
        } else {
            rebuilds.push(&one.name);
            rebuilt(old, one, &mut tables);
        }
    }
    // An index and a trigger go away with their table, and a view stops the change of the tables that it reads.
    let is_gone = |one: &Definition| one.kind != "view" && rebuilds.iter().any(|table| is_name(table, &one.table));
    let stays = |one: &Definition| {
        let other = find(to, one).map(|at| &to[at]);
        let is_free = one.kind != "view" || rebuilds.is_empty();
        is_free && !is_gone(one) && other.is_some_and(|other| is_same(&one.text, &other.text))
    };
    for one in from.iter().rev().filter(|one| one.kind != "table" && !stays(one) && !is_gone(one)) {
        let _ = writeln!(out, "drop {} {};", one.kind, quoted_name(&one.name));
    }
    out += &tables;
    for one in to.iter().filter(|one| one.kind != "table") {
        if !find(from, one).is_some_and(|at| stays(&from[at])) {
            let _ = writeln!(out, "{};", one.text);
        }
    }
    out
}
