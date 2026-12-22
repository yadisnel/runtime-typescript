//! `rt fix`: the rewrites of the diagnostics made in the files (016 FR-009, `contracts/rewrites.md`).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use rtc_diag::fix::apply;
use rtc_diag::{Diagnostic, Edit, Report};

use crate::analysis::{Analysis, analyse};
use crate::args::Invocation;
use crate::cmd::check::{paths, printed, without_project};
use crate::commands::{Output, exit};
use crate::disk::Changed;
use crate::pool::{Threads, deep};
use crate::project::{Project, ProjectError};

const BOM: &[u8] = b"\xef\xbb\xbf";

/// Makes the rewrites of the project and prints what is left.
pub fn run(invocation: &Invocation) -> Output {
    let fixed = Project::find(invocation).and_then(|project| {
        let check = Check { paths: paths(invocation), threads: Threads::of(invocation.value("--jobs")), project };
        let fixed = deep(|| check.fixed())?;
        Ok((check.project, fixed))
    });
    let (project, Fixed { files, made, analysis }) = match fixed {
        Ok(fixed) => fixed,
        Err(error) => return without_project(invocation, error),
    };
    for (path, bytes) in &files.0 {
        if let Err(error) = fs::write(path, bytes) {
            let shown = PathBuf::from(path);
            let shown = shown.strip_prefix(&project.folder).unwrap_or(&shown).display();
            return Output::error(&format!("cannot write `{shown}`: {error}"), exit::ENVIRONMENT);
        }
    }
    let report = Report::new(analysis.found);
    let mut output = printed(invocation, &report, &analysis.sources);
    if report.fails(false) {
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
    analysis: Analysis,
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
    best: Option<(Changed, Analysis)>,
}

impl Check {
    /// Makes rewrites until none is left that can be made: one may bring to light another.
    fn fixed(&self) -> Result<Fixed, ProjectError> {
        let files = Changed::default();
        let analysis = analyse(&self.project, &self.paths, self.threads, &files)?;
        let mut fixed = Fixed { files, made: 0, analysis };
        loop {
            let report = Report::new(fixed.analysis.found.clone());
            let proposed: Vec<&Diagnostic> = report.diagnostics.iter().filter(|d| !d.edits.is_empty()).collect();
            let mut round = Round { chosen: Vec::new(), best: None };
            self.choose(&fixed, &proposed, &mut round)?;
            let made = fixed.made + round.chosen.len();
            let Some((files, analysis)) = round.best else { return Ok(fixed) };
            fixed = Fixed { files, made, analysis };
        }
    }

    /// Adds to the round those of `proposed` that give no new error: all at once, or each half by itself.
    fn choose<'d>(&self, from: &Fixed, proposed: &[&'d Diagnostic], round: &mut Round<'d>) -> Result<(), ProjectError> {
        if proposed.is_empty() {
            return Ok(());
        }
        let trial: Vec<&Diagnostic> = round.chosen.iter().chain(proposed).copied().collect();
        if let Some(files) = self.with(from, &trial) {
            let analysis = analyse(&self.project, &self.paths, self.threads, &files)?;
            let before = round.best.as_ref().map_or(&from.analysis, |(_, analysis)| analysis);
            if improves(before, &analysis) {
                *round = Round { chosen: trial, best: Some((files, analysis)) };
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
            let source = &from.analysis.sources[file];
            let path = self.project.folder.join(&source.path).to_str()?.to_owned();
            let text = apply(&source.text, &edits)?.text;
            let marked = from.analysis.graph.modules[file].source.starts_with(BOM);
            let mark = if marked { BOM } else { &[] };
            files.0.insert(path, [mark, text.as_bytes()].concat());
        }
        Some(files)
    }
}

/// Whether there are fewer diagnostics, and in no file more of a code than there were.
fn improves(before: &Analysis, after: &Analysis) -> bool {
    let counts = |analysis: &Analysis| {
        let mut counts: BTreeMap<(String, &'static str), usize> = BTreeMap::new();
        for d in &analysis.found {
            let path = d.primary.as_ref().map(|p| analysis.sources[p.span.file].path.clone()).unwrap_or_default();
            *counts.entry((path, d.code)).or_default() += 1;
        }
        counts
    };
    let old = counts(before);
    after.found.len() < before.found.len()
        && counts(after).iter().all(|(place, count)| old.get(place).is_some_and(|old| count <= old))
}
