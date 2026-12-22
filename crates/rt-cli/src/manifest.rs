//! `rt.toml` (040 FR-006, `contracts/manifest-schema.md`): the manifest read once, each key checked against the
//! schema, and a `project::manifest` diagnostic for every key it does not have and every value of another kind.

use std::ops::Range;

use rt_toml::tree::{self, Item, Key, Table, Value};
use rtc_diag::{Code, Diagnostic, Span};

use crate::schema::{Kind, SCHEMA};

/// The manifest of a project.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    root: Table,
}

/// Reads the manifest `text`, the file number `file` of the diagnostics.
///
/// # Errors
///
/// A `project::manifest` diagnostic for each thing wrong: the syntax first, and when it is right, the keys.
pub fn read(text: &str, file: usize) -> Result<Manifest, Vec<Diagnostic>> {
    let root = tree::parse(text).map_err(|errors| {
        errors.into_iter().map(|error| at(file, &error.span, error.message)).collect::<Vec<Diagnostic>>()
    })?;
    let mut checker = Checker { file, found: Vec::new() };
    checker.table(&root, &[]);
    checker.required(&root);
    if checker.found.is_empty() { Ok(Manifest { root }) } else { Err(checker.found) }
}

impl Manifest {
    /// Every key, in the order of the file.
    #[must_use]
    pub const fn root(&self) -> &Table {
        &self.root
    }

    /// The value of a path of keys (`build.deny_warnings`).
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut parts = path.split('.');
        let mut item = self.root.get(parts.next()?)?;
        for part in parts {
            let Value::Table(table) = &item.value else { return None };
            item = table.get(part)?;
        }
        Some(&item.value)
    }

    /// The text of a path; empty when the manifest does not give it.
    #[must_use]
    pub fn text(&self, path: &str) -> &str {
        match self.get(path) {
            Some(Value::String(text)) => text,
            _ => "",
        }
    }

    /// Whether a switch is on.
    #[must_use]
    pub fn on(&self, path: &str) -> bool {
        matches!(self.get(path), Some(Value::Boolean(true)))
    }

    /// The names a table declares (`dependencies`, `crates`), in order.
    #[must_use]
    pub fn names(&self, path: &str) -> Vec<&str> {
        match self.get(path) {
            Some(Value::Table(table)) => table.iter().map(|(key, _)| key.name.as_str()).collect(),
            _ => Vec::new(),
        }
    }
}

fn at(file: usize, span: &Range<usize>, message: impl Into<String>) -> Diagnostic {
    let offset = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let span = Span { file, start: offset(span.start), end: offset(span.end) };
    let diagnostic = Code::ProjectManifest.diagnostic(message).at(span, "");
    Diagnostic { help: None, ..diagnostic }
}

struct Checker {
    file: usize,
    found: Vec<Diagnostic>,
}

/// A path as `rt.toml` writes it: a key that is not a plain word goes in quotes.
fn shown(path: &[&str]) -> String {
    let plain = |key: &str| !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    let key = |key: &&str| if plain(key) { (*key).to_owned() } else { format!("\"{key}\"") };
    path.iter().map(key).collect::<Vec<_>>().join(".")
}

/// Whether a path of the schema, whose parts may be `*`, starts with `path`; gives what follows.
fn after<'s>(rule: &'s str, path: &[&str]) -> Option<&'s str> {
    let mut rest = rule;
    for part in path {
        let (first, next) = rest.split_once('.').unwrap_or((rest, ""));
        if first != "*" && first != *part {
            return None;
        }
        rest = next;
    }
    Some(rest)
}

/// The rules of the schema for the key at `path`: what follows it in each one, and what the whole rule takes. A rule
/// that names the key leaves out those that take any name, so `dependencies.policy` is not a dependency.
fn rules_of(path: &[&str]) -> Vec<(&'static str, Kind)> {
    let depth = path.len() - 1;
    let taken: Vec<(bool, &'static str, Kind)> = SCHEMA
        .iter()
        .filter_map(|(rule, kind)| Some((rule.split('.').nth(depth) == Some(path[depth]), after(rule, path)?, *kind)))
        .collect();
    let named = taken.iter().any(|(named, ..)| *named);
    taken.into_iter().filter(|(by_name, ..)| *by_name == named).map(|(_, rest, kind)| (rest, kind)).collect()
}

impl Checker {
    /// Checks the keys of the table at `path`.
    fn table(&mut self, table: &Table, path: &[&str]) {
        for (key, item) in table.iter() {
            let full: Vec<&str> = path.iter().copied().chain([key.name.as_str()]).collect();
            let rules = rules_of(&full);
            match (rules.iter().find(|(rest, _)| rest.is_empty()), rules.is_empty()) {
                (Some((_, kind)), _) => self.value(&full, item, *kind),
                (None, false) => self.section(&full, item),
                (None, true) => self.unknown(path, key),
            }
        }
    }

    fn section(&mut self, path: &[&str], item: &Item) {
        match &item.value {
            Value::Table(table) => self.table(table, path),
            other => self.wrong(path, "a table", other, &item.span),
        }
    }

    fn unknown(&mut self, path: &[&str], key: &Key) {
        let place = if path.is_empty() { "`rt.toml`".to_owned() } else { format!("`[{}]`", shown(path)) };
        let mut diagnostic = at(self.file, &key.span, format!("{place} has no key `{}`", key.name));
        let known: Vec<&str> = SCHEMA
            .iter()
            .filter_map(|(rule, _)| after(rule, path))
            .map(|rest| rest.split('.').next().unwrap_or(rest))
            .filter(|name| !name.is_empty() && *name != "*")
            .collect();
        if let Some(near) = rtc_diag::explain::nearest(&key.name, known) {
            diagnostic = diagnostic.help(format!("did you mean \"{near}\"?"));
        }
        self.found.push(diagnostic);
    }

    fn wrong(&mut self, path: &[&str], expected: &str, value: &Value, span: &Range<usize>) {
        self.found.push(at(self.file, span, format!("`{}` is {expected}, and this is {}", shown(path), value.kind())));
    }

    fn value(&mut self, path: &[&str], item: &Item, kind: Kind) {
        match kind.check(&item.value) {
            Ok(()) => {}
            Err(None) => self.wrong(path, &kind.name(), &item.value, &item.span),
            Err(Some(reason)) => self.found.push(at(self.file, &item.span, format!("`{}` {reason}", shown(path)))),
        }
    }

    /// The keys every manifest of a package has.
    fn required(&mut self, root: &Table) {
        let package = root.get("package");
        // The root of a workspace may have no package of its own.
        if package.is_none() && root.get("workspace").is_some() {
            return;
        }
        let Some(Item { value: Value::Table(table), span }) = package else {
            if package.is_none() {
                self.found.push(at(self.file, &(0..0), "`rt.toml` has no `[package]`"));
            }
            return;
        };
        for name in ["name", "version"] {
            if table.get(name).is_none() {
                self.found.push(at(self.file, span, format!("`[package]` has no `{name}`")));
            }
        }
    }
}
