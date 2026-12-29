//! The statements between two schemas of MySQL or MariaDB, from what `show create table` gives.

use super::{Definition, Parts, is_same, parts};
use crate::words::words;

/// What a part of `create table` that is not a column starts with. The server writes the names of the columns between
/// quotes.
const OF_TABLE: [&str; 9] =
    ["constraint", "primary", "unique", "key", "fulltext", "spatial", "vector", "check", "period"];
/// The kinds that go away before the tables change and come after them, in the order that makes them.
const OVER_TABLES: [&str; 3] = ["view", "function", "procedure"];
const TRIGGER: &str = "trigger";

/// `name` between the quotes of the server.
fn quoted(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn has(rule: &str, word: &str) -> bool {
    words(rule).iter().any(|one| one.eq_ignore_ascii_case(word))
}

fn is_reference(rule: &&str) -> bool {
    has(rule, "foreign")
}

/// What takes a rule away in `alter table`.
fn without(rule: &str) -> String {
    let all = words(rule);
    let name = all.iter().find(|word| word.starts_with('`')).copied().unwrap_or_default();
    match all.first().map(|word| word.to_lowercase()).as_deref() {
        Some("primary") => "drop primary key".to_owned(),
        Some("constraint") if is_reference(&rule) => format!("drop foreign key {name}"),
        Some("constraint" | "check") => format!("drop constraint {name}"),
        _ => format!("drop key {name}"),
    }
}

/// The options of a table, without the next number of its rows.
fn options(end: &str) -> String {
    let is_kept = |word: &&str| !word.to_uppercase().starts_with("AUTO_INCREMENT=");
    end.split(' ').filter(is_kept).collect::<Vec<_>>().join(" ")
}

/// The rules that are not among the `others`: those that refer to other tables, or the rest.
fn new_ones<'t>(rules: &[&'t str], others: &[&str], are_references: bool) -> Vec<&'t str> {
    let is_new = |rule: &&str| !others.iter().any(|other| is_same(rule, other));
    rules.iter().copied().filter(|rule| is_reference(rule) == are_references && is_new(rule)).collect()
}

/// What `alter table` says to go from `old` to `new`, but the rules that refer to other tables.
fn changes(old: &Parts<'_>, new: &Parts<'_>) -> Vec<String> {
    let column = |parts: &Parts<'_>, name: &str| {
        parts.columns.iter().find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, text)| (*text).to_owned())
    };
    let mut out: Vec<String> = new_ones(&old.rules, &new.rules, false).into_iter().map(without).collect();
    let gone = old.columns.iter().filter(|(name, _)| column(new, name).is_none());
    out.extend(gone.map(|(name, _)| format!("drop column {}", quoted(name))));
    let mut before: Option<&str> = None;
    for (name, text) in &new.columns {
        match column(old, name) {
            Some(other) if is_same(&other, text) => {}
            Some(_) => out.push(format!("modify column {text}")),
            None => {
                let place = before.map_or_else(|| "first".to_owned(), |name| format!("after {}", quoted(name)));
                out.push(format!("add column {text} {place}"));
            }
        }
        before = Some(name);
    }
    out.extend(new_ones(&new.rules, &old.rules, false).into_iter().map(|rule| format!("add {rule}")));
    if options(old.end) != options(new.end) {
        out.push(options(new.end));
    }
    out
}

/// The rules of `one` that refer to other tables and that it does not have among `others`.
fn new_references<'t>(one: &'t Definition, others: &[&Definition]) -> Vec<&'t str> {
    let other = others.iter().find(|other| other.name == one.name).and_then(|other| parts(&other.text, &OF_TABLE));
    let there = other.map(|parts| parts.rules).unwrap_or_default();
    parts(&one.text, &OF_TABLE).map_or_else(Vec::new, |parts| new_ones(&parts.rules, &there, true))
}

/// `create table`, without the rules that refer to other tables: these may not be there yet.
fn created(table: &Definition) -> String {
    let Some(parts) = parts(&table.text, &OF_TABLE) else { return table.text.clone() };
    let columns = parts.columns.iter().map(|(_, text)| *text);
    let rules = parts.rules.iter().copied().filter(|rule| !is_reference(rule));
    let inside: Vec<String> = columns.chain(rules).map(|part| format!("  {part}")).collect();
    let text = format!("create table {} (\n{}\n) {}", quoted(&table.name), inside.join(",\n"), options(parts.end));
    text.trim_end().to_owned()
}

/// The views in an order where each one comes after those that it reads.
fn in_order(views: Vec<&Definition>) -> Vec<&Definition> {
    let (mut left, mut out) = (views, Vec::new());
    while !left.is_empty() {
        let reads = |one: &Definition| {
            left.iter().any(|other| other.name != one.name && one.text.contains(&quoted(&other.name)))
        };
        // The server has no views in a circle, but a column may have the name of a view.
        let next = left.iter().position(|one| !reads(one)).unwrap_or(0);
        out.push(left.remove(next));
    }
    out
}

/// The statements for the tables: the rules between them go first and come last.
fn tables(from: &[&Definition], to: &[&Definition], out: &mut Vec<String>) {
    for one in from {
        let gone = new_references(one, to).into_iter().map(without);
        out.extend(gone.map(|what| format!("alter table {} {what}", quoted(&one.name))));
    }
    let is_gone = |one: &&&Definition| !to.iter().any(|other| other.name == one.name);
    out.extend(from.iter().filter(is_gone).map(|one| format!("drop table {}", quoted(&one.name))));
    for one in to {
        let Some(old) = from.iter().find(|other| other.name == one.name) else {
            out.push(created(one));
            continue;
        };
        let (Some(before), Some(after)) = (parts(&old.text, &OF_TABLE), parts(&one.text, &OF_TABLE)) else { continue };
        let changes = changes(&before, &after);
        if !changes.is_empty() {
            // In one statement, because a column that counts its rows and its key need each other.
            out.push(format!("alter table {}\n  {}", quoted(&one.name), changes.join(",\n  ")));
        }
    }
    for one in to {
        let added = new_references(one, from);
        out.extend(added.into_iter().map(|rule| format!("alter table {} add {rule}", quoted(&one.name))));
    }
}

/// The statements that go from `from` to `to`; none when they are the same.
#[must_use]
pub fn statements(from: &[Definition], to: &[Definition]) -> String {
    let of = |all: &'static str, one: &Definition| one.kind == all;
    let old: Vec<&Definition> = from.iter().filter(|one| of("table", one)).collect();
    let new: Vec<&Definition> = to.iter().filter(|one| of("table", one)).collect();
    let gone = from.iter().filter(|one| !to.contains(one));
    let mut out = Vec::new();
    for one in gone {
        // A trigger goes away with its table.
        let is_said = of(TRIGGER, one) && new.iter().any(|table| table.name == one.table);
        if is_said || OVER_TABLES.contains(&one.kind.as_str()) {
            out.push(format!("drop {} {}", one.kind, quoted(&one.name)));
        }
    }
    tables(&old, &new, &mut out);
    let made = |kind| to.iter().filter(move |one| of(kind, one) && !from.contains(one));
    let routines = made("function").chain(made("procedure"));
    let views = in_order(made("view").collect());
    out.extend(routines.chain(views).chain(made(TRIGGER)).map(|one| one.text.clone()));
    super::script(&out)
}
