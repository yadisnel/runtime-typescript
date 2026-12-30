//! A project checked whole, with what the rules of `rt lint` find in it (063 FR-003).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rt_lint::{SourceFile, lint, lint_alone};
use rtc_diag::Diagnostic;
use rtc_resolve::provider::SourceProvider;
use rtc_resolve::rules::Root;

use crate::analysis::{Analysis, Imported, built, chosen};
use crate::assets::Making;
use crate::disk::Once;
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
    let files = &Once::new(files);
    let mut roots = project.entries(files, &context);
    let read_outside: Vec<String> = roots.entries.iter().map(|entry| entry.path.clone()).collect();
    let named = if paths.is_empty() { Vec::new() } else { chosen(project, files, &roots, paths)? };
    let more = named.iter().filter(|entry| !read_outside.contains(&entry.path)).cloned();
    roots.entries.extend(more);
    let mut analysis = built(project, &context, &roots, (threads, Making::Types), files, Imported::Whole)?;
    let modules = &analysis.graph.modules;
    let is_named = |id: &usize| modules[*id].root == Root::Project && named.iter().any(|e| e.path == modules[*id].path);
    let chosen = (!paths.is_empty()).then(|| (0..modules.len()).filter(is_named).collect());
    let found = lint(&analysis.checked.program, &of_project(&analysis, &read_outside));
    let found: Vec<Diagnostic> = found.into_iter().filter(|one| !analysis.content.has(one)).collect();
    analysis.found.extend(found);
    Ok(Linted { analysis, chosen })
}

/// Checks one file of the project, by its path on the disk, with the interfaces of the modules that it reaches, and
/// runs on it the rules that look at a module by itself: those about who uses what it exports, or about what the
/// functions it calls do, need the whole project.
///
/// # Errors
///
/// When the manifest of a dependency is wrong, or the file is not one of TypeScript in the project.
pub fn alone(
    project: &Project,
    path: &Path,
    threads: Threads,
    files: &(dyn SourceProvider + Sync),
) -> Result<Analysis, ProjectError> {
    let context = project.context()?;
    let files = &Once::new(files);
    let mut roots = project.entries(files, &context);
    roots.entries = chosen(project, files, &roots, &[path.to_owned()])?;
    let read_outside: Vec<String> = roots.entries.iter().map(|entry| entry.path.clone()).collect();
    let mut analysis = built(project, &context, &roots, (threads, Making::Types), files, Imported::Interface)?;
    let own = analysis.graph.entries.clone();
    let files = of_project(&analysis, &read_outside);
    let found = files.iter().filter(|file| own.contains(&file.source));
    let found: Vec<Diagnostic> = found.flat_map(|file| lint_alone(&analysis.checked.program, &files, file)).collect();
    analysis.found.extend(found);
    analysis.found.retain(|d| d.primary.as_ref().is_some_and(|primary| own.contains(&primary.span.file)));
    Ok(analysis)
}

/// The files of the project that have types.
pub(crate) fn of_project<'a>(analysis: &'a Analysis, read_outside: &[String]) -> Vec<SourceFile<'a>> {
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
