//! A project checked whole, with what the rules of `rt lint` find in it (063 FR-003).

use std::collections::HashMap;
use std::path::PathBuf;

use rt_lint::{SourceFile, lint};
use rtc_diag::Diagnostic;
use rtc_resolve::entries::entries;
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::Root;

use crate::analysis::{Analysis, built, chosen};
use crate::pool::Threads;
use crate::project::{Project, ProjectError};

/// A project with the findings of the compiler and those of the rules, of every module.
#[derive(Debug)]
pub struct Linted {
    /// The project.
    pub analysis: Analysis,
    /// The modules that the paths of the command name; none when it has no paths.
    chosen: Option<Vec<usize>>,
}

/// Checks the project and runs the rules. The files of `paths` are added to those its entry points reach, and
/// [`Linted::findings`] gives only theirs: who imports a name of theirs is known all the same.
///
/// # Errors
///
/// When the manifest of a dependency is wrong, or one of the paths does not exist.
pub fn linted(
    project: &Project,
    paths: &[PathBuf],
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Linted, ProjectError> {
    let context = project.context()?;
    let mut roots = entries(files, &context.project);
    let read_outside: Vec<String> = roots.entries.iter().map(|entry| entry.path.clone()).collect();
    let named = if paths.is_empty() { Vec::new() } else { chosen(project, &roots, paths)? };
    let more = named.iter().filter(|entry| !read_outside.contains(&entry.path)).cloned();
    roots.entries.extend(more);
    let mut analysis = built(project, &context, &roots, threads, files);
    let modules = &analysis.graph.modules;
    let is_named = |id: &usize| modules[*id].root == Root::Project && named.iter().any(|e| e.path == modules[*id].path);
    let chosen = (!paths.is_empty()).then(|| (0..modules.len()).filter(is_named).collect());
    let found = lint(&analysis.checked.program, &of_project(&analysis, &read_outside));
    analysis.found.extend(found);
    Ok(Linted { analysis, chosen })
}

/// The files of the project that have types.
fn of_project<'a>(analysis: &'a Analysis, read_outside: &[String]) -> Vec<SourceFile<'a>> {
    let modules = &analysis.graph.modules;
    let place: HashMap<usize, usize> = analysis.typed.iter().enumerate().map(|(file, id)| (*id, file)).collect();
    let own = analysis.typed.iter().enumerate().filter(|(_, id)| modules[**id].root == Root::Project);
    own.map(|(file, id)| {
        let module = &modules[*id];
        let to = |edge: &'a rtc_resolve::graph::Edge| Some((edge.specifier.as_str(), *place.get(&edge.target?)?));
        SourceFile {
            file,
            source: *id,
            path: &module.path,
            text: &analysis.sources[*id].text,
            entry: read_outside.contains(&module.path),
            imports: module.imports.iter().filter_map(to).collect(),
        }
    })
    .collect()
}

impl Linted {
    /// Whether the command asks about the place of a diagnostic.
    #[must_use]
    pub fn asks(&self, d: &Diagnostic) -> bool {
        let Some(chosen) = &self.chosen else { return true };
        d.primary.as_ref().is_none_or(|primary| chosen.contains(&primary.span.file))
    }

    /// What is found in the modules the command asks about.
    #[must_use]
    pub fn findings(&self) -> Vec<Diagnostic> {
        self.analysis.found.iter().filter(|d| self.asks(d)).cloned().collect()
    }

    /// How many modules of the project the command asks about.
    #[must_use]
    pub fn modules(&self) -> usize {
        let of_project = || self.analysis.graph.modules.iter().filter(|module| module.root == Root::Project).count();
        self.chosen.as_ref().map_or_else(of_project, Vec::len)
    }
}
