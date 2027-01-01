//! The coverage of a program whose text has the line `// @covers`: what it gives ends with a line for each
//! statement, function and way of a branch, with its place and how many times it ran.
//!
//! With a line `// @at-most: <count> <file>`, the program may run that many statements of the file of `std/`, each one
//! as many times as it runs: it says how much work something takes, whatever the machine does meanwhile.

use rtc_lower::coverage::{Counted, Coverage, Place};
use rtc_types::ir::Program;

use super::covered_library;

/// What asks for it, in a line of its own.
const COVERS: &str = "\n// @covers\n";

/// The start of the line that limits the work of a file of the library.
const AT_MOST: &str = "// @at-most: ";

fn is_asked(text: &str) -> bool {
    text.contains(COVERS)
}

/// The most statements that the program of `text` may run of a module, and its name.
fn limit(text: &str) -> Option<(u64, String)> {
    let (count, file) = text.lines().find_map(|line| line.strip_prefix(AT_MOST))?.split_once(' ')?;
    Some((count.parse().expect("a number of statements"), format!("rt:{file}")))
}

/// Checks that limit, once the program has run.
pub fn check_limit(text: &str) {
    let Some((most, module)) = limit(text) else { return };
    let ran = covered_library::statements(&module);
    assert!((1..=most).contains(&ran), "the program runs {ran} statements of {module}, and may run from 1 to {most}");
}

/// The modules that the build of `text` counts.
pub fn asked(text: &str) -> Counted {
    if is_asked(text) {
        Counted::Program
    } else if covered_library::is_asked() || limit(text).is_some() {
        Counted::Library
    } else {
        Counted::Nothing
    }
}

/// The places that the test of `program`, whose main file is `text`, writes with their numbers. Those of the library
/// are written apart.
pub fn places(counted: Counted, program: &Program, text: &str) -> Vec<(String, u32)> {
    match counted {
        Counted::Nothing => Vec::new(),
        Counted::Program => own_places(program, text),
        Counted::Library => {
            covered_library::keep(program);
            Vec::new()
        }
    }
}

fn own_places(program: &Program, text: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for module in &Coverage::of(program).modules {
        let mut add = |what: &str, place: Place| {
            let before = &text[..place.at as usize];
            let column = before.len() - before.rfind('\n').map_or(0, |at| at + 1) + 1;
            out.push((format!("{}:{column} {what}", before.matches('\n').count() + 1), place.number));
        };
        module.statements.iter().for_each(|place| add("statement", *place));
        module.functions.iter().for_each(|function| add(&format!("function {}", function.name), function.place));
        for (at, branch) in module.branches.iter().enumerate() {
            branch.ways.iter().for_each(|way| add(&format!("way of branch {at}"), *way));
        }
    }
    out
}

/// A line for each place, with how many times the program has gone through it.
pub fn counted(places: &[(String, u32)]) -> String {
    let counts = rt_abi::test_entry::counts();
    let count = |number: u32| counts.get(number as usize).copied().unwrap_or(0);
    places.iter().map(|(place, number)| ["\n", place, ": ", &count(*number).to_string()].concat()).collect()
}
