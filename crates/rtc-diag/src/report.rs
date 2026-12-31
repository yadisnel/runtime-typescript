//! The diagnostics of a run as they are shown: in order, once each, with a limit per file.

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

/// The diagnostics of a file, and how many of them are still to be shown.
#[derive(Default)]
struct Places {
    found: usize,
    errors: usize,
    others: usize,
}

/// The file of a diagnostic, and whether it is an error; none for one of the project as a whole.
fn placed(diagnostic: &Diagnostic) -> Option<(usize, bool)> {
    let primary = diagnostic.primary.as_ref()?;
    Some((primary.span.file, diagnostic.severity == Severity::Error))
}

impl Report {
    /// Orders `found`, drops the repeated ones and keeps [`PER_FILE`] of each file: its first errors, and its first
    /// warnings and notes in the places that the errors leave.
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
        let mut of_file: BTreeMap<usize, Places> = BTreeMap::new();
        for (file, is_error) in found.iter().filter_map(placed) {
            let places = of_file.entry(file).or_default();
            places.found += 1;
            places.errors += usize::from(is_error);
        }
        for places in of_file.values_mut() {
            places.errors = places.errors.min(PER_FILE);
            places.others = PER_FILE - places.errors;
        }
        let hidden = of_file.iter().filter(|(_, p)| p.found > PER_FILE).map(|(file, p)| (*file, p.found - PER_FILE));
        let hidden = hidden.collect();
        found.retain(|d| {
            let Some((file, is_error)) = placed(d) else { return true };
            let Some(places) = of_file.get_mut(&file) else { return true };
            let left = if is_error { &mut places.errors } else { &mut places.others };
            let is_shown = *left > 0;
            *left = left.saturating_sub(1);
            is_shown
        });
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
