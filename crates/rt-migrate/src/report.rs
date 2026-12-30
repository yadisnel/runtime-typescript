//! The report of a migration: what was converted in each file, and what is left with its reason.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// What happened to the parts of the files, by the paths they had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    files: BTreeMap<String, Parts>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Parts {
    converted: Vec<String>,
    left: Vec<String>,
}

impl Report {
    /// Adds a part of `file` that is converted.
    pub fn converted(&mut self, file: &str, part: String) {
        self.files.entry(file.to_owned()).or_default().converted.push(part);
    }

    /// Adds a part of `file` that stays as it was, and why.
    pub fn left(&mut self, file: &str, part: &str, why: &str) {
        self.files.entry(file.to_owned()).or_default().left.push(format!("{part}: {why}"));
    }

    /// Adds the whole of `file` as a part that stays as it was, and why.
    pub fn left_whole(&mut self, file: &str, why: &str) {
        self.left(file, &format!("`{file}`"), why);
    }

    /// How many parts are converted, and how many are left.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        self.files.values().fold((0, 0), |(done, left), parts| (done + parts.converted.len(), left + parts.left.len()))
    }

    /// The report in Markdown.
    #[must_use]
    pub fn markdown(&self) -> String {
        let named = |count: usize| format!("{count} {}", if count == 1 { "part" } else { "parts" });
        let (done, left) = self.counts();
        let mut out = format!("# Migration report\n\nThe new project has {} of the old one converted", named(done));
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
        out
    }
}
