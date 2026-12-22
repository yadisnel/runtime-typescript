//! The diagnostics of a run as they are shown (016 FR-007, FR-008): in order, once each, with a limit per file.

use std::collections::{BTreeMap, HashSet};

use crate::diagnostic::{Diagnostic, Severity};

/// How many diagnostics of one file are shown.
pub const PER_FILE: usize = 100;

/// The diagnostics of a run, ready to render.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Those of the project as a whole first, then by file and position, each code once per span.
    pub diagnostics: Vec<Diagnostic>,
    /// The files with more than [`PER_FILE`], each with how many are not shown.
    pub hidden: Vec<(usize, usize)>,
    /// How many errors were found, shown or not.
    pub errors: usize,
    /// How many warnings were found, shown or not.
    pub warnings: usize,
}

impl Report {
    /// Orders `found`, drops the repeated ones and keeps the first [`PER_FILE`] of each file.
    #[must_use]
    pub fn new(mut found: Vec<Diagnostic>) -> Self {
        found.sort_by_key(|d| d.primary.as_ref().map(|p| p.span));
        let mut seen = HashSet::new();
        found.retain(|d| match &d.primary {
            Some(primary) => seen.insert((d.code, primary.span)),
            None => true,
        });
        let count = |severity| found.iter().filter(|d| d.severity == severity).count();
        let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
        let mut of_file: BTreeMap<usize, usize> = BTreeMap::new();
        found.retain(|d| {
            let Some(primary) = &d.primary else { return true };
            let shown = of_file.entry(primary.span.file).or_default();
            *shown += 1;
            *shown <= PER_FILE
        });
        let hidden = of_file.into_iter().filter(|(_, n)| *n > PER_FILE).map(|(file, n)| (file, n - PER_FILE)).collect();
        Self { diagnostics: found, hidden, errors, warnings }
    }

    /// Whether the run fails: with an error, or with a warning when warnings are denied (`--deny-warnings` or
    /// `[build] deny_warnings = true`).
    #[must_use]
    pub const fn fails(&self, deny_warnings: bool) -> bool {
        self.errors > 0 || (deny_warnings && self.warnings > 0)
    }

    /// The text of the note for a file with more diagnostics than are shown.
    #[must_use]
    pub fn hidden_note(count: usize) -> String {
        let (noun, verb) = if count == 1 { ("diagnostic", "is") } else { ("diagnostics", "are") };
        format!("{count} more {noun} in this file {verb} not shown")
    }

    /// The closing line: `2 errors, 1 warning`; nothing for a clean run.
    #[must_use]
    pub fn summary(&self) -> Option<String> {
        let counted = |n: usize, noun: &str| match n {
            0 => None,
            1 => Some(format!("1 {noun}")),
            n => Some(format!("{n} {noun}s")),
        };
        let parts: Vec<String> =
            [counted(self.errors, "error"), counted(self.warnings, "warning")].into_iter().flatten().collect();
        if parts.is_empty() { None } else { Some(parts.join(", ")) }
    }
}
