//! rt's type checker (007): it checks the programs of the subset of 003 as the official TypeScript compiler does and
//! reports each type error with a code of [`codes`], at the span the official compiler reports.
//!
//! The checker is a library without I/O: the driver hands it the text of each module.

#![forbid(unsafe_code)]

use rtc_syntax::parse::{FileKind, parse_file};

mod binder;
mod builtins;
mod check_decl;
mod check_expr;
pub mod codes;
mod flow;
mod infer;
pub mod intern;
mod objects;
mod patterns;
pub mod relate;

/// One module of the program: its name, as imports name it, and its text.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// The module's path, relative to the project's `src`.
    pub name: &'a str,
    /// The source text.
    pub text: &'a str,
}

/// A type error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// A code of [`codes::CODES`].
    pub code: &'static str,
    /// The index of the file in the list given to [`check`].
    pub file: usize,
    /// The byte offset of the error's start in its file.
    pub start: u32,
    /// The byte offset after its end.
    pub end: u32,
    /// What is wrong, in plain English.
    pub message: String,
}

/// What checking a program gives.
#[derive(Clone, Debug, Default)]
pub struct Checked {
    /// The type errors, in the order of the files and, in a file, of their starts.
    pub diagnostics: Vec<Diagnostic>,
}

/// Checks the modules of a program. A file with a syntax error has no module to check; its syntax errors are
/// reported by `rtc-syntax`.
#[must_use]
pub fn check(files: &[File<'_>]) -> Checked {
    let mut diagnostics = Vec::new();
    for (index, file) in files.iter().enumerate() {
        let tsx = std::path::Path::new(file.name).extension().is_some_and(|e| e.eq_ignore_ascii_case("tsx"));
        let kind = if tsx { FileKind::Tsx } else { FileKind::Ts };
        let parsed = parse_file(file.text.as_bytes(), kind);
        let Some(module) = parsed.program else { continue };
        let mut checker = binder::Checker::new(index);
        checker.check_module(&module);
        let mut found = checker.diagnostics;
        found.sort_by_key(|d| (d.start, d.end));
        // A part checked twice (the elaboration of `satisfies`) reports the same error once, as the official compiler does.
        found.dedup();
        diagnostics.extend(found);
    }
    Checked { diagnostics }
}
