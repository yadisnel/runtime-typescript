//! `rt.lock` (040 FR-007, 059 FR-004): the exact version and the checksum of every package, read by the commands that
//! build and written only by the resolver. The same lock is always the same text, so a change of the file is a change
//! of a version.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;
use std::{fs, io};

use rt_names::LOCK_FILE;
use rt_toml::tree::{self, Item, Table, Value};
use rtc_diag::{Code, Diagnostic, Report, Source, Span};

use crate::archive::CHECKSUM;
use crate::name::is_name;
use crate::trouble::Trouble;
use crate::verify::{Provenance, is_signer};
use crate::version::Version;

/// The version of the format.
const VERSION: i64 = 1;

/// The locked packages of a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lock {
    /// The packages of rt, one version of each (059 FR-003), by name.
    pub packages: Vec<Package>,
    /// The crates of Rust (060), by name and version.
    pub crates: Vec<Crate>,
}

/// A locked package.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    /// Its name, with its scope.
    pub name: String,
    /// Its exact version.
    pub version: String,
    /// Where it comes from: `registry+<address>`, `git+<address>#<commit>` or `path+<folder>`.
    pub source: String,
    /// The SHA-256 of its archive or of its tree; none for a folder of this machine (059 FR-006).
    pub checksum: Option<String>,
    /// The key of the registry that signed it (061 FR-011); none for what is not of a registry.
    pub signer: Option<String>,
    /// Whether the registry checked where it was built.
    pub is_proven: bool,
    /// The names of the packages it needs.
    pub dependencies: Vec<String>,
}

/// A locked crate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Crate {
    /// Its name.
    pub name: String,
    /// Its exact version.
    pub version: String,
    /// The SHA-256 of its archive.
    pub checksum: String,
}

impl Lock {
    /// The lock of the project in a folder; none when it has no file.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or has something wrong.
    pub fn read(folder: &Path) -> Result<Option<Self>, Trouble> {
        let path = folder.join(LOCK_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Trouble::Missing(format!("cannot read `{}`: {error}", path.display()))),
        };
        parse(&text, 0)
            .map(Some)
            .map_err(|found| Trouble::Wrong(Report::new(found), vec![Source::project(LOCK_FILE, text)]))
    }

    /// Writes the lock of the project in a folder, whole or not at all.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    pub fn write(&self, folder: &Path) -> io::Result<()> {
        let new = folder.join(format!(".{LOCK_FILE}.{}", std::process::id()));
        fs::write(&new, self.text()).and_then(|()| fs::rename(&new, folder.join(LOCK_FILE))).inspect_err(|_| {
            // The error of the write is the one to tell; the file may not even exist.
            let _ = fs::remove_file(&new);
        })
    }

    /// The text of the lock, with its packages and their dependencies in order.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("# Written by rt. Do not edit it by hand.\nversion = {VERSION}\n");
        let packages: BTreeSet<&Package> = self.packages.iter().collect();
        for package in packages {
            out.push_str("\n[[package]]\n");
            pair(&mut out, "name", &package.name);
            pair(&mut out, "version", &package.version);
            pair(&mut out, "source", &package.source);
            if let Some(checksum) = &package.checksum {
                pair(&mut out, "checksum", checksum);
            }
            if let Some(signer) = &package.signer {
                pair(&mut out, "signer", signer);
            }
            if package.is_proven {
                pair(&mut out, "provenance", Provenance::Verified.name());
            }
            let names: BTreeSet<&String> = package.dependencies.iter().collect();
            let names: Vec<String> = names.into_iter().map(|name| quoted(name)).collect();
            let _ = writeln!(out, "dependencies = [{}]", names.join(", "));
        }
        let crates: BTreeSet<&Crate> = self.crates.iter().collect();
        for one in crates {
            out.push_str("\n[[crate]]\n");
            pair(&mut out, "name", &one.name);
            pair(&mut out, "version", &one.version);
            pair(&mut out, "checksum", &one.checksum);
        }
        out
    }
}

fn pair(out: &mut String, key: &str, value: &str) {
    let _ = writeln!(out, "{key} = {}", quoted(value));
}

/// A text between the quotes of TOML.
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Reads a lock, the file number `file` of the diagnostics.
///
/// # Errors
///
/// A `project::lock` diagnostic for each thing wrong.
pub fn parse(text: &str, file: usize) -> Result<Lock, Vec<Diagnostic>> {
    let mut reader = Reader { file, found: Vec::new() };
    let lock = match tree::parse(text) {
        Ok(root) => reader.lock(&root),
        Err(errors) => {
            for error in errors {
                reader.wrong(&error.span, error.message);
            }
            Lock::default()
        }
    };
    if reader.found.is_empty() { Ok(lock) } else { Err(reader.found) }
}

struct Reader {
    file: usize,
    found: Vec<Diagnostic>,
}

impl Reader {
    fn wrong(&mut self, span: &Range<usize>, message: impl Into<String>) {
        let offset = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let span = Span { file: self.file, start: offset(span.start), end: offset(span.end) };
        self.found.push(Code::ProjectLock.diagnostic(message).at(span, ""));
    }

    fn lock(&mut self, root: &Table) -> Lock {
        match root.get("version") {
            Some(Item { value: Value::Integer(VERSION), .. }) => {}
            Some(Item { value: Value::Integer(newer), span }) if *newer > VERSION => {
                self.wrong(span, format!("the file has the format {newer}, and this version of rt reads {VERSION}"));
                return Lock::default();
            }
            Some(item) => self.wrong(&item.span, format!("`version` is {VERSION}")),
            None => self.wrong(&(0..0), "the file has no `version`"),
        }
        self.keys(root, "the file", &["version", "package", "crate"]);
        let packages = self.tables(root, "package").into_iter().filter_map(|item| self.package(item)).collect();
        let crates = self.tables(root, "crate").into_iter().filter_map(|item| self.one_crate(item)).collect();
        let lock = Lock { packages, crates };
        self.names(root, &lock);
        lock
    }

    /// The tables of `[[name]]`.
    fn tables<'a>(&mut self, root: &'a Table, name: &str) -> Vec<&'a Item> {
        match root.get(name) {
            None => Vec::new(),
            Some(Item { value: Value::Array(items), .. }) => items.iter().collect(),
            Some(item) => {
                self.wrong(&item.span, format!("`{name}` is a list of tables: `[[{name}]]`"));
                Vec::new()
            }
        }
    }

    fn keys(&mut self, table: &Table, owner: &str, known: &[&str]) {
        for (key, _) in table.iter().filter(|(key, _)| !known.contains(&key.name.as_str())) {
            self.wrong(&key.span, format!("{owner} has no key `{}`", key.name));
        }
    }

    fn package(&mut self, item: &Item) -> Option<Package> {
        let known = ["name", "version", "source", "checksum", "signer", "provenance", "dependencies"];
        let table = self.table(item, "[[package]]", &known)?;
        let name = self.text(item, table, "name", is_name, "the name of a package");
        let version = self.text(item, table, "version", is_version, "a version, as in \"1.0.0\"");
        let form = "`registry+`, `git+` or `path+` and an address";
        let source = self.text(item, table, "source", is_source, form);
        let local = source.as_ref().is_some_and(|source| source.starts_with("path+"));
        let checksum = if local && table.get("checksum").is_none() {
            None
        } else {
            Some(self.text(item, table, "checksum", is_checksum, "`sha256:` and 64 hexadecimal digits")?)
        };
        let mut optional = |key: &str, right: fn(&str) -> bool, form: &str| {
            table.get(key).and_then(|_| self.text(item, table, key, right, form))
        };
        let signer = optional("signer", is_signer, "`ed25519:` and 32 hexadecimal digits");
        let is_verified = |text: &str| text == Provenance::Verified.name();
        let is_proven = optional("provenance", is_verified, "\"verified\", or it is absent").is_some();
        let dependencies = self.dependencies(item, table);
        Some(Package { name: name?, version: version?, source: source?, checksum, signer, is_proven, dependencies })
    }

    fn one_crate(&mut self, item: &Item) -> Option<Crate> {
        let table = self.table(item, "[[crate]]", &["name", "version", "checksum"])?;
        let name = self.text(item, table, "name", |text| !text.is_empty(), "a name");
        let version = self.text(item, table, "version", is_version, "a version, as in \"1.0.0\"");
        let checksum = self.text(item, table, "checksum", is_checksum, "`sha256:` and 64 hexadecimal digits");
        Some(Crate { name: name?, version: version?, checksum: checksum? })
    }

    fn table<'a>(&mut self, item: &'a Item, owner: &str, known: &[&str]) -> Option<&'a Table> {
        let Value::Table(table) = &item.value else {
            self.wrong(&item.span, format!("`{owner}` is a table"));
            return None;
        };
        self.keys(table, &format!("`{owner}`"), known);
        Some(table)
    }

    fn text(&mut self, owner: &Item, table: &Table, key: &str, right: fn(&str) -> bool, form: &str) -> Option<String> {
        match table.get(key) {
            Some(Item { value: Value::String(text), .. }) if right(text) => return Some(text.clone()),
            Some(item) => self.wrong(&item.span, format!("`{key}` is {form}")),
            None => self.wrong(&owner.span, format!("this table has no `{key}`")),
        }
        None
    }

    fn dependencies(&mut self, owner: &Item, table: &Table) -> Vec<String> {
        let name = |item: &Item| if let Value::String(name) = &item.value { Some(name.clone()) } else { None };
        match table.get("dependencies") {
            Some(Item { value: Value::Array(items), span }) => {
                let names: Vec<String> = items.iter().filter_map(name).collect();
                if names.len() != items.len() {
                    self.wrong(span, "`dependencies` is a list of names");
                }
                names
            }
            Some(item) => {
                self.wrong(&item.span, "`dependencies` is a list of names");
                Vec::new()
            }
            None => {
                self.wrong(&owner.span, "this table has no `dependencies`");
                Vec::new()
            }
        }
    }

    /// One version of each package, and no dependency that is not locked.
    fn names(&mut self, root: &Table, lock: &Lock) {
        if !self.found.is_empty() {
            return;
        }
        let known: BTreeSet<&str> = lock.packages.iter().map(|package| package.name.as_str()).collect();
        let mut seen = BTreeSet::new();
        for (package, item) in lock.packages.iter().zip(self.tables(root, "package")) {
            if !seen.insert(package.name.as_str()) {
                self.wrong(&item.span, format!("`{}` is twice in the file", package.name));
            }
            for name in package.dependencies.iter().filter(|name| !known.contains(name.as_str())) {
                self.wrong(&item.span, format!("`{}` needs `{name}`, which is not in the file", package.name));
            }
        }
        let mut seen = BTreeSet::new();
        for (one, item) in lock.crates.iter().zip(self.tables(root, "crate")) {
            if !seen.insert((&one.name, &one.version)) {
                self.wrong(&item.span, format!("the crate `{}` {} is twice in the file", one.name, one.version));
            }
        }
    }
}

fn is_version(text: &str) -> bool {
    Version::parse(text).is_some()
}

fn is_source(text: &str) -> bool {
    match text.split_once('+') {
        Some(("registry" | "path", address)) => !address.is_empty(),
        Some(("git", address)) => address.split_once('#').is_some_and(|(address, commit)| {
            !address.is_empty() && commit.len() >= 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())
        }),
        _ => false,
    }
}

fn is_checksum(text: &str) -> bool {
    let digits = text.strip_prefix(CHECKSUM).unwrap_or_default();
    digits.len() == 64 && digits.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
