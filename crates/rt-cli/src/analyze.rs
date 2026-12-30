//! The report of `rt build --analyze` (053 FR-014): what takes the room of an executable, and what changed since the build
//! before it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::cmd::clean::size;

/// The file of the report in the folder of the results.
pub const REPORT: &str = "analyze.html";

/// What takes room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The whole executable.
    Executable,
    /// A section of the executable.
    Section,
    /// A module of the program, of a package or of the standard library.
    Module,
    /// A library of the runtime, or of a crate of the project.
    Library,
    /// A file that the program serves.
    Asset,
}

impl Kind {
    const ALL: [Self; 5] = [Self::Executable, Self::Section, Self::Module, Self::Library, Self::Asset];

    fn name(self) -> &'static str {
        match self {
            Self::Executable => "executable",
            Self::Section => "section",
            Self::Module => "module",
            Self::Library => "library",
            Self::Asset => "asset",
        }
    }

    /// The title of its table and what it says.
    fn title(self) -> (&'static str, &'static str) {
        match self {
            Self::Executable => ("Executable", "The file, with its symbols and its debugging information."),
            Self::Section => ("Sections", "What the system loads when the program starts."),
            Self::Module => {
                ("Modules", "The code and the data of each module, without the functions that nothing calls.")
            }
            Self::Library => ("Libraries", "The runtime and the native code, without what nothing calls."),
            Self::Asset => ("Assets", "The files that the program serves, as they are before any compression."),
        }
    }
}

/// The bytes of each thing of a build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes(BTreeMap<(Kind, String), u64>);

impl Sizes {
    /// Adds `bytes` to those of `name`.
    pub fn add(&mut self, kind: Kind, name: &str, bytes: u64) {
        *self.0.entry((kind, name.to_owned())).or_default() += bytes;
    }

    /// The text of a file: a line for each thing.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.iter().fold(String::new(), |mut text, ((kind, name), bytes)| {
            // Writing to a string cannot fail.
            let _ = writeln!(text, "{} {bytes} {name}", kind.name());
            text
        })
    }

    /// Reads what [`text`](Self::text) wrote.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let line = |line: &str| {
            let mut parts = line.splitn(3, ' ');
            let (kind, bytes) = (parts.next()?, parts.next()?.parse().ok()?);
            let kind = Kind::ALL.into_iter().find(|one| one.name() == kind)?;
            Some(((kind, parts.next()?.to_owned()), bytes))
        };
        text.lines().map(line).collect::<Option<_>>().map(Self)
    }

    fn of(&self, kind: Kind) -> impl Iterator<Item = (&str, u64)> {
        self.0.iter().filter(move |((own, _), _)| *own == kind).map(|((_, name), bytes)| (name.as_str(), *bytes))
    }
}

/// The sizes of the last build and of the one before it that was not the same.
#[derive(Debug)]
pub struct History {
    last: PathBuf,
    before: PathBuf,
}

impl History {
    /// That of the builds whose objects are in `folder`.
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self { last: folder.with_extension("sizes"), before: folder.with_extension("sizes.before") }
    }

    /// Keeps the sizes of a build.
    ///
    /// # Errors
    ///
    /// A file that cannot be written.
    pub fn keep(&self, sizes: &Sizes) -> io::Result<()> {
        let text = sizes.text();
        match fs::read_to_string(&self.last) {
            Ok(last) if last == text => return Ok(()),
            Ok(last) => fs::write(&self.before, last)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        fs::write(&self.last, text)
    }

    /// The page of the last build of `program`.
    ///
    /// # Errors
    ///
    /// The sizes of the last build are not there.
    pub fn page(&self, program: &str) -> io::Result<String> {
        let last = Sizes::read(&fs::read_to_string(&self.last)?).ok_or(io::ErrorKind::InvalidData)?;
        let before = fs::read_to_string(&self.before).ok().and_then(|text| Sizes::read(&text));
        Ok(page(program, &last, before.as_ref()))
    }
}

const STYLE: &str = ":root{color-scheme:light dark}\
body{font:14px/1.5 system-ui,sans-serif;max-width:960px;margin:32px auto;padding:0 16px}\
h1{font-size:28px;margin:0}h2{font-size:16px;margin:32px 0 0}p{font-size:13px;margin:4px 0 12px}\
table{border-collapse:collapse;width:100%}\
th,td{text-align:right;padding:4px 8px;border-bottom:1px solid color-mix(in srgb,currentColor 15%,transparent)}\
th{font-size:12px;font-weight:500}\
th:first-child,td:first-child{text-align:left;overflow-wrap:anywhere}\
td{font-variant-numeric:tabular-nums;white-space:nowrap}td:first-child{white-space:normal;font-weight:500}\
meter{width:120px}";

/// The page of the report, which needs no other file.
#[must_use]
pub fn page(program: &str, last: &Sizes, before: Option<&Sizes>) -> String {
    let title = escaped(program);
    let mut out = format!(
        "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>Size of {title}</title>\n\
         <style>{STYLE}</style>\n<h1>Size of {title}</h1>\n"
    );
    if before.is_none() {
        out.push_str("<p>There is no build before this one, so nothing is compared.</p>\n");
    }
    for kind in Kind::ALL {
        table(&mut out, kind, last, before);
    }
    out
}

/// A line of a table: the bytes now, and those of the build before.
struct Row<'a> {
    name: &'a str,
    bytes: u64,
    before: Option<u64>,
}

/// The table of `kind`, the largest thing first, with those that the build before had and this one does not.
fn table(out: &mut String, kind: Kind, last: &Sizes, before: Option<&Sizes>) {
    let now: BTreeMap<&str, u64> = last.of(kind).collect();
    let old: BTreeMap<&str, u64> = before.into_iter().flat_map(|before| before.of(kind)).collect();
    let names: BTreeSet<&str> = now.keys().chain(old.keys()).copied().collect();
    if names.is_empty() {
        return;
    }
    let row = |name| Row {
        name,
        bytes: now.get(name).copied().unwrap_or(0),
        before: before.map(|_| old.get(name).copied().unwrap_or(0)),
    };
    let mut rows: Vec<Row<'_>> = names.into_iter().map(row).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.bytes));
    let (title, text) = kind.title();
    let total = Row { name: "Total", bytes: now.values().sum(), before: before.map(|_| old.values().sum()) };
    // Writing to a string cannot fail.
    let _ = writeln!(out, "<h2>{title}</h2>\n<p>{text}</p>\n<table>\n<tr><th>Name<th>Size<th>Share<th>Change");
    for row in &rows {
        line(out, row, total.bytes);
    }
    if rows.len() > 1 {
        line(out, &total, total.bytes);
    }
    out.push_str("</table>\n");
}

fn line(out: &mut String, row: &Row<'_>, total: u64) {
    let (name, bytes) = (escaped(row.name), row.bytes);
    let change = match row.before {
        None => String::new(),
        Some(before) if before == bytes => "0".to_owned(),
        Some(before) => {
            let sign = if bytes > before { '+' } else { '\u{2212}' };
            format!("{sign}{}", size(bytes.abs_diff(before)))
        }
    };
    let _ = writeln!(
        out,
        "<tr><td>{name}<td title=\"{bytes} bytes\">{}<td><meter max=\"{}\" value=\"{bytes}\"></meter><td>{change}",
        size(bytes),
        total.max(1)
    );
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(all: &[(Kind, &str, u64)]) -> Sizes {
        let mut sizes = Sizes::default();
        for (kind, name, bytes) in all {
            sizes.add(*kind, name, *bytes);
        }
        sizes
    }

    #[test]
    fn the_sizes_come_back_from_their_text() {
        let own =
            sizes(&[(Kind::Asset, "a b.css", 3), (Kind::Module, "src/main.ts", 2), (Kind::Module, "src/main.ts", 5)]);
        assert_eq!(own.text(), "module 7 src/main.ts\nasset 3 a b.css\n");
        assert_eq!(Sizes::read(&own.text()), Some(own));
        for wrong in ["module", "module x a", "thing 1 a", "module 1"] {
            assert_eq!(Sizes::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_page_has_the_change_of_each_thing() {
        let before =
            sizes(&[(Kind::Module, "a.ts", 3000), (Kind::Module, "gone.ts", 10), (Kind::Module, "same.ts", 5)]);
        let last =
            sizes(&[(Kind::Module, "a.ts", 1000), (Kind::Module, "<new>.ts", 2000), (Kind::Module, "same.ts", 5)]);
        let page = page("shop", &last, Some(&before));
        let rows: Vec<(&str, &str)> = page
            .lines()
            .filter_map(|line| line.strip_prefix("<tr><td>"))
            .map(|row| (row.split('<').next().unwrap_or_default(), row.rsplit("<td>").next().unwrap_or_default()))
            .collect();
        let less = |bytes| format!("\u{2212}{}", size(bytes));
        let expected = [
            ("&lt;new>.ts", format!("+{}", size(2000))),
            ("a.ts", less(2000)),
            ("same.ts", "0".to_owned()),
            ("gone.ts", less(10)),
            ("Total", less(10)),
        ];
        let expected: Vec<(&str, &str)> = expected.iter().map(|(name, change)| (*name, change.as_str())).collect();
        assert_eq!(rows, expected);
        assert!(!page.contains("Assets"), "a table with nothing is left out");
        assert!(super::page("shop", &last, None).contains("nothing is compared"));
    }
}
