//! Module summaries (007 T020, FR-009): what a module shows the modules that import it, its exported names with
//! their types as the official compiler writes them, the members of the named types among them, and a hash of that. A change that keeps a module's summary,
//! inside a function body for one, leaves its importers as they were checked; a change of the summary sends them to
//! be checked again, and theirs on in turn.

use std::fmt::Write as _;

use crate::describe::{Shape, shapes};
use crate::ir::Program;

/// The interface a module exports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The index of the module's file.
    pub file: usize,
    /// Its exported names, sorted, each with its type.
    pub exports: Vec<(String, String)>,
    /// The named types its exports lead to, with their members.
    pub shapes: Vec<Shape>,
    /// The files of the modules it imports or re-exports from.
    pub imports: Vec<usize>,
    /// The BLAKE3 hash of the exports and the shapes.
    pub hash: [u8; 32],
}

/// The summary of each module of a checked program, in the order of the files.
#[must_use]
pub fn summaries(program: &Program) -> Vec<Summary> {
    let mut out: Vec<Summary> = program
        .modules
        .iter()
        .map(|module| {
            let shown = module.exports.iter().chain(&module.exported_types);
            let mut exports: Vec<(String, String)> =
                shown.clone().map(|(name, ty)| (name.clone(), program.types.display(*ty))).collect();
            exports.sort();
            exports.dedup();
            let shapes = shapes(program, shown.map(|(_, ty)| *ty));
            let mut text = String::new();
            for (name, ty) in &exports {
                text.push_str(name);
                text.push_str(": ");
                text.push_str(ty);
                text.push('\n');
            }
            for shape in &shapes {
                let _ = writeln!(text, "{shape:?}");
            }
            Summary {
                file: module.file,
                exports,
                shapes,
                imports: module.imports.clone(),
                hash: rt_blake3::hash(text.as_bytes()),
            }
        })
        .collect();
    out.sort_by_key(|s| s.file);
    out
}

/// The files to check again after `changed` files changed, given the summaries `before` and `after` the change:
/// the changed files, and the importers of each module whose summary changed, transitively, sorted.
#[must_use]
pub fn affected(before: &[Summary], after: &[Summary], changed: &[usize]) -> Vec<usize> {
    let hash = |summaries: &[Summary], file: usize| summaries.iter().find(|s| s.file == file).map(|s| s.hash);
    let mut result: Vec<usize> = changed.to_vec();
    let mut pending: Vec<usize> = changed.to_vec();
    while let Some(file) = pending.pop() {
        if hash(before, file) == hash(after, file) {
            continue;
        }
        for importer in after.iter().filter(|s| s.imports.contains(&file)) {
            if !result.contains(&importer.file) {
                result.push(importer.file);
                pending.push(importer.file);
            }
        }
    }
    result.sort_unstable();
    result
}
