//! What an API of another framework is in rt (016 FR-012), from the rows of `catalogue/equivalents.toml`.

use crate::explain;

/// A row of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Equivalent {
    /// The names of the API. A `*` between dots stands for any name, as in `prisma.*.findMany`.
    pub from: &'static [&'static str],
    /// The framework it is from.
    pub framework: &'static str,
    /// What rt has for it.
    pub rt: &'static str,
    /// What to know about it.
    pub notes: &'static str,
    /// A module that uses it, with elements or without them.
    pub example: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/equivalents.rs"));

/// Every row, in the order of the table.
#[must_use]
pub fn all() -> &'static [Equivalent] {
    &ROWS
}

/// The rows of an API. A name that no row has whole is looked for without its capitals, and then as the end of a longer
/// one: `findMany` for `prisma.*.findMany`.
#[must_use]
pub fn find(api: &str) -> Vec<&'static Equivalent> {
    let api = api.trim().trim_end_matches("()");
    let lower = api.to_lowercase();
    let with = |is: &dyn Fn(&str) -> bool| ROWS.iter().filter(|row| row.from.iter().any(|name| is(name))).collect();
    let ways: [&dyn Fn(&str) -> bool; 3] =
        [&|name| is_named(name, api), &|name| is_named(&name.to_lowercase(), &lower), &|name| {
            name.strip_suffix(api).is_some_and(|start| !api.is_empty() && start.ends_with('.'))
        }];
    ways.into_iter().map(with).find(|rows: &Vec<_>| !rows.is_empty()).unwrap_or_default()
}

/// What is said of an API that no row has, with the names nearest to it.
#[must_use]
pub fn unknown(api: &str) -> String {
    let names = ROWS.iter().flat_map(|row| row.from.iter().copied());
    format!("there is no equivalence for `{api}`{}", explain::hint(api, names))
}

/// Whether a name of the table is this one, part by part.
fn is_named(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.split('.'), name.split('.'));
    pattern.clone().count() == name.clone().count() && pattern.zip(name).all(|(p, n)| p == n || p == "*")
}

/// A row as `rt explain --from` prints it.
#[must_use]
pub fn render(row: &Equivalent) -> String {
    let example: Vec<String> =
        row.example.lines().map(|line| if line.is_empty() { "\n".to_owned() } else { format!("  {line}\n") }).collect();
    let Equivalent { from, framework, rt, notes, .. } = row;
    format!("{} ({framework})\n\nIn rt: {rt}\n\n{notes}\n\n{}", from.join(", "), example.concat())
}
