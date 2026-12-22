//! The programs of `crates/rtc-tests/lower` and `crates/rtc-tests/std`, lowered and with their preemption points.

use std::path::Path;

use rtc_analysis::analyze;
use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::parallel::Here;
use rtc_lower::{Options, async_sm, lower, preempt, stack_check};
use rtc_types::{File, check};

use crate::{Test, cases};

/// The message of an error, from the first line of the program: the runtime function that throws it and what it is
/// given, or the name of a binding read too early.
fn message(thrown: &str) -> String {
    match thrown.split_once(": ") {
        Some(("rt_index_gap_fail", given)) => {
            let (index, length) = given.split_once(' ').expect("an index and a length");
            format!("The index {index} is past the end of an array of length {length}")
        }
        Some(("rt_null_assertion_fail", _)) => "The value is null or undefined".to_owned(),
        Some(("rt_property_type_fail", name)) => {
            format!("The property '{name}' holds a value that its type does not admit")
        }
        Some(("rt_cast_fail", name)) => format!("The value is not of the type '{name}'"),
        _ => format!("Cannot access '{thrown}' before initialization"),
    }
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text as `main.ts`.
fn files(text: &str) -> Vec<(String, String)> {
    let named = |part: &str| part.split_once('\n').map(|(name, text)| (name.trim().to_owned(), text.to_owned()));
    let files: Vec<(String, String)> = text.split("// @filename: ").skip(1).filter_map(named).collect();
    if files.is_empty() { vec![("main.ts".to_owned(), text.to_owned())] } else { files }
}

/// What a program that ends the process writes, from its first line. The test gives it a wrong annotation: every object
/// literal goes to the arena.
pub fn abort(text: &str) -> Option<&str> {
    text.lines().next().and_then(|line| line.strip_prefix("// @aborts: "))
}

pub fn read(text: &str, out: &Path) -> Test {
    let parts = files(text);
    let inputs: Vec<File<'_>> = parts.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&inputs);
    assert_eq!(checked.diagnostics, []);
    let main = parts.iter().position(|(name, _)| name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let mut analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    if abort(text).is_some() {
        for ((_, kind), allocation) in &mut analysis.escape.allocations {
            if *kind == AllocationKind::Object {
                allocation.region = Region::Arena;
            }
        }
    }
    let lowered = lower(analysis, &inputs, Options::default());
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut program = lowered.program;
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    let main = program.modules.iter().find_map(|module| module.signature_of("main.ts#run")).expect("a `run`");
    program.modules.push(cases::runner(&main.ret, &program.initializers));
    if abort(text).is_some() {
        return Test { program, expected: vec![("the program".to_owned(), "the end of the process".to_owned())] };
    }
    let expected = match text.lines().next().and_then(|line| line.strip_prefix("// @throws: ")) {
        Some(thrown) => message(thrown),
        None => std::fs::read_to_string(out).expect("what the program gives"),
    };
    Test { program, expected: vec![("the program".to_owned(), expected)] }
}
