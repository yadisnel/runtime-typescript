//! The coverage of a program whose text has the line `// @covers`: what it gives ends with a line for each
//! statement, function and way of a branch, with its place and how many times it ran.

use rtc_lower::coverage::{Counted, Coverage, Place};
use rtc_types::ir::Program;

use super::covered_library;

/// What asks for it, in a line of its own.
const COVERS: &str = "\n// @covers\n";

fn is_asked(text: &str) -> bool {
    text.contains(COVERS)
}

/// The modules that the build of `text` counts.
pub fn asked(text: &str) -> Counted {
    if is_asked(text) {
        Counted::Program
    } else if covered_library::is_asked() {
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
