//! What the tests of the passes share: a program checked without errors.

use rtc_types::ir::Program;
use rtc_types::{File, check};

/// The function that the programs give their values to, which the runtime would have: no code of the library runs.
const SHOW: &str = "\ndeclare function show(...values: unknown[]): void;\n";

/// The program of `files`, given as name and text, which must have no type errors. A file that calls `show` gets its
/// declaration at the end, where it moves no line.
pub fn program(files: &[(&str, &str)]) -> Program {
    let with_show = |text: &str| {
        if text.contains("show(") || text.contains("show?.(") { format!("{text}{SHOW}") } else { text.to_owned() }
    };
    let files: Vec<(&str, String)> = files.iter().map(|(name, text)| (*name, with_show(text))).collect();
    let files: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    checked.program
}
