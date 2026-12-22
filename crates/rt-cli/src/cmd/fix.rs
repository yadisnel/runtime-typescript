//! `rt fix`: the rewrites of the diagnostics made in the files (016 FR-009, `contracts/rewrites.md`).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use rt_project::analysis::Analysis;
use rt_project::disk::Changed;
use rt_project::linted::{Linted, linted};
use rt_project::pool::{Threads, deep};
use rt_project::project::{Project, ProjectError};
use rtc_diag::fix::apply;
use rtc_diag::{Diagnostic, Edit, Report, Severity};

use crate::args::Invocation;
use crate::cmd::check::{paths, printed, without_project};
use crate::cmd::project;
use crate::commands::{Output, exit};

/// How the codes of the rules start.
const RULES: &str = "lint::";
const BOM: &[u8] = b"\xef\xbb\xbf";

/// Makes the rewrites of the project and prints what is left.
pub fn run(invocation: &Invocation) -> Output {
    match project(invocation) {
        Ok(project) => made(invocation, project, &Shown { rules: false, deny_warnings: false }),
        Err(error) => without_project(invocation, error),
    }
}

/// What a command prints of what is left.
pub(super) struct Shown {
    /// Whether the findings of the rules are printed: `rt fix` leaves them to `rt lint`.
    pub rules: bool,
    /// Whether a warning makes the command fail.
    pub deny_warnings: bool,
}

/// Makes the rewrites of a project and prints what is left.
pub(super) fn made(invocation: &Invocation, project: Project, shown: &Shown) -> Output {
    let check = Check { paths: paths(invocation), threads: Threads::of(invocation.value("--jobs")), project };
    let Fixed { files, made, linted } = match deep(|| check.fixed()) {
        Ok(fixed) => fixed,
        Err(error) => return without_project(invocation, error),
    };
    for (path, bytes) in &files.0 {
        if let Err(error) = fs::write(path, bytes) {
            let shown = PathBuf::from(path);
            let shown = shown.strip_prefix(&check.project.folder).unwrap_or(&shown).display();
            return Output::error(&format!("cannot write `{shown}`: {error}"), exit::ENVIRONMENT);
        }
    }
    let mut found = linted.findings();
    found.retain(|d| shown.rules || !d.code.starts_with(RULES));
    let report = Report::new(found);
    let mut output = printed(invocation, &report, &linted.analysis.sources);
    if report.fails(shown.deny_warnings) {
        output.code = exit::FAILURE;
    }
    if !invocation.has("--quiet") {
        output.err.push_str(&summary(made, files.0.len()));
    }
    output
}

fn summary(made: usize, files: usize) -> String {
    let counted = |n: usize, noun: &str| format!("{n} {noun}{}", if n == 1 { "" } else { "s" });
    match made {
        0 => "there is nothing to rewrite\n".to_owned(),
        _ => format!("made {} in {}\n", counted(made, "rewrite"), counted(files, "file")),
    }
}

/// A project with its rewrites made in memory.
struct Fixed {
    files: Changed,
    made: usize,
    linted: Linted,
}

/// How the project is checked each time.
struct Check {
    project: Project,
    paths: Vec<PathBuf>,
    threads: Threads,
}

/// The rewrites of a round that are kept, and the project with them.
struct Round<'d> {
    chosen: Vec<&'d Diagnostic>,
    best: Option<(Changed, Linted)>,
}

impl Check {
    /// Makes rewrites until none is left that can be made: one may bring to light another.
    fn fixed(&self) -> Result<Fixed, ProjectError> {
        let files = Changed::default();
        let linted = linted(&self.project, &self.paths, self.threads, &files)?;
        let mut fixed = Fixed { files, made: 0, linted };
        loop {
            let report = Report::new(fixed.linted.findings());
            let proposed: Vec<&Diagnostic> = report.diagnostics.iter().filter(|d| !d.edits.is_empty()).collect();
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
