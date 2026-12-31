//! `rt lint`: the rules, over the typed IR, with the diagnostics of the compiler. A rule has its page
//! in the catalogue, a severity that nothing changes, and no comment turns it off.

#![forbid(unsafe_code)]

mod canonical;
mod functions;
mod module;
pub mod names;
mod nodes;
mod queries;
mod rules;
mod words;

use std::collections::HashMap;

use rtc_diag::Diagnostic;
use rtc_types::ir::Program;

pub use canonical::Canonical;
use module::Module;
pub use queries::{Piece, Query};

/// A file of the project.
#[derive(Clone, Debug)]
pub struct SourceFile<'a> {
    /// Its index in the checked program.
    pub file: usize,
    /// Its index in the list of sources the diagnostics point into.
    pub source: usize,
    /// Its path from the folder of the project.
    pub path: &'a str,
    /// Its text.
    pub text: &'a str,
    /// Whether something outside the program reads its exports: an entry point.
    pub entry: bool,
    /// The file of the checked program each of its imports leads to, by the specifier.
    pub imports: HashMap<&'a str, usize>,
}

/// The texts of the files, by their index in the checked program.
fn texts<'a>(files: &[SourceFile<'a>]) -> HashMap<usize, &'a str> {
    files.iter().map(|file| (file.file, file.text)).collect()
}

/// What the rules that look at a module by itself find in one of the files, in no order.
#[must_use]
pub fn lint_alone(program: &Program, files: &[SourceFile<'_>], file: &SourceFile<'_>) -> Vec<Diagnostic> {
    let texts = texts(files);
    let mut found = Vec::new();
    if let Some(module) = Module::of(program, file, &texts) {
        for rule in rules::OF_A_MODULE {
            rule(&module, &mut found);
        }
    }
    found
}

/// The queries of the files whose text they say whole.
#[must_use]
pub fn queries(program: &Program, files: &[SourceFile<'_>]) -> Vec<Query> {
    let texts = texts(files);
    files.iter().filter_map(|file| Module::of(program, file, &texts)).flat_map(|one| queries::queries(&one)).collect()
}

/// What the metadata of each file say of its canonical URL, by the index of its source.
#[must_use]
pub fn canonicals(program: &Program, files: &[SourceFile<'_>]) -> HashMap<usize, Canonical> {
    let texts = texts(files);
    let modules = files.iter().filter_map(|file| Module::of(program, file, &texts));
    modules.map(|module| (module.file.source, canonical::canonical(&module))).collect()
}

/// What the rules find in the files of a project, in no order.
#[must_use]
pub fn lint(program: &Program, files: &[SourceFile<'_>]) -> Vec<Diagnostic> {
    let texts = texts(files);
    let modules: Vec<Module<'_>> = files.iter().filter_map(|file| Module::of(program, file, &texts)).collect();
    let mut found = Vec::new();
    for module in &modules {
        for rule in rules::OF_A_MODULE {
            rule(module, &mut found);
        }
    }
    rules::access::check(&modules, &mut found);
    // What a module that does not parse imports is not known.
    if modules.len() == files.len() {
        rules::exports::check(&modules, &mut found);
    }
    found
}
