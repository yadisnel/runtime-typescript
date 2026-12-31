//! The report of a migration: what was converted in each file, and what is left with its reason.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::Range;

use crate::File;

/// What happened to the parts of the files, by the paths they had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    files: BTreeMap<String, Parts>,
    /// The npm packages that the new one still imports, each with its files and what to do instead.
    packages: BTreeMap<String, (BTreeSet<String>, String)>,
    /// How many lines the old project has, without the empty ones.
    lines: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Parts {
    converted: Vec<String>,
    left: Vec<String>,
    /// The numbers of the lines of those that are left.
    lines: BTreeSet<usize>,
}

impl Report {
    /// The report of a project with these files, before anything is converted.
    #[must_use]
    pub fn of(files: &[File]) -> Self {
        let lines = files.iter().map(|file| written(&file.text, 0..file.text.len()).count()).sum();
        Self { lines, ..Self::default() }
    }

    /// Adds a part of `file` that is converted.
    pub fn converted(&mut self, file: &str, part: String) {
        self.files.entry(file.to_owned()).or_default().converted.push(part);
    }

    /// Adds a part of `file` that stays as it was, and why. It is at `at` in the text of the file.
    pub fn left(&mut self, (file, text): (&str, &str), at: Range<usize>, part: &str, why: &str) {
        let parts = self.files.entry(file.to_owned()).or_default();
        parts.left.push(format!("{part}: {why}"));
        parts.lines.extend(written(text, at));
    }

    /// Adds the whole of `file` as a part that stays as it was, and why.
    pub fn left_whole(&mut self, (file, text): (&str, &str), why: &str) {
        self.left((file, text), 0..text.len(), &format!("`{file}`"), why);
    }

    /// Adds an npm package that `file` of the new project imports, and what to do instead.
    pub fn package(&mut self, name: &str, file: &str, instead: String) {
        let (files, _) = self.packages.entry(name.to_owned()).or_insert_with(|| (BTreeSet::new(), instead));
        files.insert(format!("`{file}`"));
    }

    /// Adds what the conversion after this one says of the same project.
    pub fn join(&mut self, next: Self) {
        self.packages.extend(next.packages);
        for (file, parts) in next.files {
            let own = self.files.entry(file).or_default();
            own.converted.extend(parts.converted);
            own.left.extend(parts.left);
            own.lines.extend(parts.lines);
        }
    }

    /// How many parts are converted, and how many are left.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        self.files.values().fold((0, 0), |(done, left), parts| (done + parts.converted.len(), left + parts.left.len()))
    }

    /// How many lines are in no part that is left, and how many there are, without the empty ones.
    #[must_use]
    pub fn lines(&self) -> (usize, usize) {
        let left: usize = self.files.values().map(|parts| parts.lines.len()).sum();
        (self.lines - left, self.lines)
    }

    /// The report in Markdown.
    #[must_use]
    pub fn markdown(&self) -> String {
        let named = |count: usize| format!("{count} {}", if count == 1 { "part" } else { "parts" });
        let (done, left) = self.counts();
        let (new, all) = self.lines();
        let done = named(done);
        let mut out = format!(
            "# Migration report\n\nThe new project has {done} of the old one converted, {new} of its {all} lines"
        );
        let _ = match left {
            0 => writeln!(out, "."),
            left => writeln!(out, ". You have {} to finish by hand.", named(left)),
        };
        for (file, parts) in &self.files {
            let _ = write!(out, "\n## `{file}`\n\n");
            for (title, list) in [("Converted", &parts.converted), ("To finish by hand", &parts.left)] {
                if !list.is_empty() {
                    let _ = writeln!(out, "- {title}");
                    out.extend(list.iter().map(|part| format!("  - {part}\n")));
                }
            }
        }
        if !self.packages.is_empty() {
            out.push_str("\n## Packages\n\nrt does not use npm packages, and the new project still imports these:\n\n");
        }
        for (name, (files, instead)) in &self.packages {
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            let _ = writeln!(out, "- `{name}` in {}: {instead}", files.join(", "));
        }
        out
    }
}

/// The numbers of the lines of `text` that have something at `at`.
fn written(text: &str, at: Range<usize>) -> impl Iterator<Item = usize> {
    let mut start = 0;
    let lines = text.split_inclusive('\n').enumerate().map(move |(number, line)| {
        let own = start..start + line.len();
        start = own.end;
        (number, own, line)
    });
    let own = lines.filter(move |(_, own, line)| own.start < at.end && at.start < own.end && !line.trim().is_empty());
    own.map(|(number, ..)| number)
}
