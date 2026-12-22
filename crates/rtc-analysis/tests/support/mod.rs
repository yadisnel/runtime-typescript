//! What the tests of the passes share: a program checked without errors.

use rtc_types::ir::Program;
use rtc_types::{File, check};

/// The program of `files`, given as name and text, which must have no type errors.
pub fn program(files: &[(&str, &str)]) -> Program {
    let files: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    checked.program
}
