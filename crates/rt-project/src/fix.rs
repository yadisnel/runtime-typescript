//! The rewrites of the diagnostics made in the files of a project (016 FR-009, `contracts/rewrites.md`), for `rt fix`,
//! `rt lint --fix` and the tool `rt_fix` of 064.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use rtc_diag::fix::apply;
use rtc_diag::{Diagnostic, Edit, Report, Severity};

use crate::analysis::Analysis;
use crate::disk::Changed;
use crate::linted::{Linted, linted};
use crate::pool::Threads;
use crate::project::{Project, ProjectError};

const BOM: &[u8] = b"\xef\xbb\xbf";

/// A project with its rewrites made in memory.
#[derive(Debug)]
pub struct Fixed {
    /// The files that change, whole, by their path after links.
    pub files: Changed,
    /// How many diagnostics had their rewrite made.
    pub made: usize,
    /// The project after them.
    pub linted: Linted,
}

/// What is rewritten, and how the project is checked each time.
#[derive(Debug)]
pub struct Check {
    /// The project.
    pub project: Project,
    paths: Vec<PathBuf>,
    threads: Threads,
    codes: Vec<String>,
}

impl Fixed {
    /// Writes the files to the disk.
    ///
    /// # Errors
    ///
    /// The first file that cannot be written, by its path in the project, and why.
    pub fn write(&self, project: &Project) -> Result<(), String> {
        for (path, bytes) in &self.files.0 {
            fs::write(path, bytes).map_err(|error| {
                let path = PathBuf::from(path);
                format!("cannot write `{}`: {error}", path.strip_prefix(&project.folder).unwrap_or(&path).display())
            })?;
        }
        Ok(())
    }
}

/// The rewrites of a round that are kept, and the project with them.
struct Round<'d> {
    chosen: Vec<&'d Diagnostic>,
    best: Option<(Changed, Linted)>,
}

impl Check {
    /// The rewrites of a project; with paths, those of their files.
    #[must_use]
    pub fn new(project: Project, paths: Vec<PathBuf>, threads: Threads) -> Self {
        Self { project, paths, threads, codes: Vec::new() }
    }

    /// Only the rewrites of the diagnostics of these codes, when there is one.
    #[must_use]
    pub fn of_codes(self, codes: Vec<String>) -> Self {
        Self { codes, ..self }
    }

    fn takes(&self, d: &Diagnostic) -> bool {
        !d.edits.is_empty() && (self.codes.is_empty() || self.codes.iter().any(|code| code == d.code))
    }

    /// Makes rewrites until none is left that can be made: one may bring to light another.
    ///
    /// # Errors
    ///
    /// As [`linted`].
    pub fn fixed(&self) -> Result<Fixed, ProjectError> {
        let files = Changed::default();
        let linted = linted(&self.project, &self.paths, self.threads, &files)?;
        let mut fixed = Fixed { files, made: 0, linted };
        loop {
            let report = Report::new(fixed.linted.findings());
            let proposed: Vec<&Diagnostic> = report.diagnostics.iter().filter(|d| self.takes(d)).collect();
            let mut round = Round { chosen: Vec::new(), best: None };
            self.choose(&fixed, &proposed, &mut round)?;
            let made = fixed.made + round.chosen.len();
            let Some((files, linted)) = round.best else { return Ok(fixed) };
            fixed = Fixed { files, made, linted };
        }
    }

    /// Adds to the round those of `proposed` that give no new error: all at once, or each half by itself.
    fn choose<'d>(&self, from: &Fixed, proposed: &[&'d Diagnostic], round: &mut Round<'d>) -> Result<(), ProjectError> {
        if proposed.is_empty() {
            return Ok(());
        }
        let trial: Vec<&Diagnostic> = round.chosen.iter().chain(proposed).copied().collect();
        if let Some(files) = self.with(from, &trial) {
            let linted = linted(&self.project, &self.paths, self.threads, &files)?;
            let before = round.best.as_ref().map_or(&from.linted, |(_, linted)| linted);
            if improves(&before.analysis, &linted.analysis) {
                *round = Round { chosen: trial, best: Some((files, linted)) };
                return Ok(());
            }
        }
        if proposed.len() > 1 {
            let (first, second) = proposed.split_at(proposed.len() / 2);
            self.choose(from, first, round)?;
            self.choose(from, second, round)?;
        }
        Ok(())
    }

    /// The files with the edits of these diagnostics; none when two meet.
    fn with(&self, from: &Fixed, chosen: &[&Diagnostic]) -> Option<Changed> {
        let mut edits: BTreeMap<usize, Vec<Edit>> = BTreeMap::new();
        for edit in chosen.iter().flat_map(|d| &d.edits) {
            edits.entry(edit.span.file).or_default().push(edit.clone());
        }
        let mut files = from.files.clone();
        for (file, edits) in edits {
            let source = &from.linted.analysis.sources[file];
            let path = self.project.folder.join(&source.path).to_str()?.to_owned();
            let text = apply(&source.text, &edits)?.text;
            let marked = from.linted.analysis.graph.modules[file].source.starts_with(BOM);
            let mark = if marked { BOM } else { &[] };
            files.0.insert(path, [mark, text.as_bytes()].concat());
        }
        Some(files)
    }
}

/// Whether there are fewer errors, or as many and fewer warnings, and in no file more errors of a code than there were.
/// A rewrite may give a warning: without its only import, an export is unused.
fn improves(before: &Analysis, after: &Analysis) -> bool {
    let counts = |analysis: &Analysis| {
        let mut counts: BTreeMap<(String, &'static str), usize> = BTreeMap::new();
        for d in analysis.found.iter().filter(|d| d.severity == Severity::Error) {
            let path = d.primary.as_ref().map(|p| analysis.sources[p.span.file].path.clone()).unwrap_or_default();
            *counts.entry((path, d.code)).or_default() += 1;
        }
        counts
    };
    let old = counts(before);
    let left = |analysis: &Analysis| {
        let errors = analysis.found.iter().filter(|d| d.severity == Severity::Error).count();
        (errors, analysis.found.len() - errors)
    };
    left(after) < left(before)
        && counts(after).iter().all(|(place, count)| old.get(place).is_some_and(|old| count <= old))
}
