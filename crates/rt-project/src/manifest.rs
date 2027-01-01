//! `rt.toml` (`contracts/manifest-schema.md`): the manifest read once, each key checked against the
//! schema, and a `project::manifest` diagnostic for every key it does not have and every value of another kind.

use std::ops::Range;

use rt_pkg::manifest::Manifest as Packages;
use rt_toml::tree::{self, Item, Key, Table, Value};
use rtc_diag::{Code, Diagnostic, Span};

use crate::schema::{Kind, SCHEMA, after, rules_of};

/// The manifest of a project.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    root: Table,
    /// What it says of the packages: those it needs, its workspace and its boundaries.
    pub packages: Packages,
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
    if !checker.found.is_empty() {
        return Err(checker.found);
    }
    let mut wrong = Vec::new();
    let packages = Packages::of(&root, text, &mut wrong);
    if wrong.is_empty() {
        return Ok(Manifest { root, packages });
    }
    Err(wrong.into_iter().map(|(span, message)| at(file, &span, message)).collect())
}

impl Manifest {
    /// Every key, in the order of the file.
    #[must_use]
    pub const fn root(&self) -> &Table {
        &self.root
    }

    /// The manifest without the value of a path of keys.
    #[must_use]
    pub fn without(&self, path: &str) -> Self {
        let path: Vec<&str> = path.split('.').collect();
        Self { root: self.root.without(&path), packages: self.packages.clone() }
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

    /// The whole number of a path, when the manifest gives it.
    #[must_use]
    pub fn number(&self, path: &str) -> Option<i64> {
        match self.get(path) {
            Some(Value::Integer(number)) => Some(*number),
            _ => None,
        }
    }

    /// Whether a switch is on.
    #[must_use]
    pub fn on(&self, path: &str) -> bool {
        matches!(self.get(path), Some(Value::Boolean(true)))
    }

    /// The texts of a list; none when the manifest does not give it.
    #[must_use]
    pub fn texts(&self, path: &str) -> Vec<&str> {
        let Some(Value::Array(items)) = self.get(path) else { return Vec::new() };
        items
            .iter()
            .filter_map(|item| if let Value::String(text) = &item.value { Some(&**text) } else { None })
            .collect()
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

impl Checker {
    /// Checks the keys of the table at `path`.
    fn table(&mut self, table: &Table, path: &[&str]) {
        for (key, item) in table.iter() {
            let full: Vec<&str> = path.iter().copied().chain([key.name.as_str()]).collect();
            let mut rules = rules_of(&full);
            // A key may be a value or a table, as `observability.rum`.
            if matches!(item.value, Value::Table(_)) && rules.iter().any(|(rest, _)| !rest.is_empty()) {
                rules.retain(|(rest, _)| !rest.is_empty());
            }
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
