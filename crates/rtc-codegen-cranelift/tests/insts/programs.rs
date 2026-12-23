//! The programs of `crates/rtc-tests/lower`, `crates/rtc-tests/std` and `crates/rtc-tests/overflow`, lowered and with
//! their preemption points. Those of `overflow`, and those whose first line starts with `// @environment`, see the native
//! types of `rt-env.d.ts`.

use std::collections::HashMap;
use std::path::Path;

use rtc_analysis::analyze;
use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::parallel::Here;
use rtc_lower::{Options, async_sm, inline, lower, preempt, stack_check};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{Checked, File, Linked, check, check_linked};

use crate::{Test, cases};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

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
        None if thrown == "ERR_INT_OVERFLOW" => "The result does not fit in its integer type".to_owned(),
        _ => format!("Cannot access '{thrown}' before initialization"),
    }
}

/// The files of a program: one per `// @filename: <name>` line, or the whole text as `main.ts`.
fn files(text: &str) -> Vec<(String, String)> {
    let named = |part: &str| part.split_once('\n').map(|(name, text)| (name.trim().to_owned(), text.to_owned()));
    let files: Vec<(String, String)> = text.split("// @filename: ").skip(1).filter_map(named).collect();
    let files = if files.is_empty() { vec![("main.ts".to_owned(), text.to_owned())] } else { files };
    let is_imported = CORE.iter().any(|(name, _)| text.contains(name));
    let core = CORE.iter().filter(|(name, _)| is_imported && (text.contains(name) || *name == NATIVE));
    files.into_iter().chain(core.map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))).collect()
}

/// What the modules of the core import.
const NATIVE: &str = "rt:lang/native.ts";
/// `Date` and `JSON`, for the programs that import them.
const CORE: [(&str, &str); 3] = [
    ("rt:lang/date.ts", include_str!("../../../../std/lang/date.ts")),
    ("rt:lang/json.ts", include_str!("../../../../std/lang/json.ts")),
    (NATIVE, include_str!("../../../../std/lang/native.ts")),
];

/// What a program that ends the process writes, from its first line. The test gives it a wrong annotation: every object
/// literal goes to the arena.
pub fn abort(text: &str) -> Option<&str> {
    text.lines().next().and_then(|line| line.strip_prefix("// @aborts: "))
}

/// Whether the output of the program at `path` is that of each build, so it runs in both.
pub fn has_two_builds(path: &Path) -> bool {
    path.parent().is_some_and(|folder| folder.ends_with("overflow"))
}

/// The program of `files` with the types of the environment. The checker adds the modules of the core after them, and
/// `rt:lang/native.ts` is one: the file of that name is not another.
fn check_native(files: &[File<'_>]) -> Checked {
    let files: Vec<File<'_>> = files.iter().filter(|file| file.name != NATIVE).copied().collect();
    let added = check(&files).program.modules.iter().find(|module| module.name == NATIVE).map(|module| module.file);
    let names = files.iter().enumerate().map(|(at, file)| (format!("./{}", file.name), at));
    let imports: HashMap<String, usize> = names.chain(added.map(|at| ("./native.ts".to_owned(), at))).collect();
    let linked = files.iter().map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file: *file, module, imports: imports.clone() }
    });
    check_linked(linked.collect(), ENVIRONMENT)
}

pub fn read(text: &str, path: &Path, release: bool) -> Test {
    let parts = files(text);
    let inputs: Vec<File<'_>> = parts.iter().map(|(name, text)| File { name, text }).collect();
    let is_native = has_two_builds(path) || text.starts_with("// @environment");
    let checked = if is_native { check_native(&inputs) } else { check(&inputs) }.link();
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
    let lowered = lower(analysis, &inputs, Options { release });
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut program = lowered.program;
    inline::run(&mut program, &lowered.inlined);
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    let main = program.modules.iter().find_map(|module| module.signature_of("main.ts#run")).expect("a `run`");
    program.modules.push(cases::runner(&main.ret, &program.initializers));
    if abort(text).is_some() {
        return Test { program, expected: vec![("the program".to_owned(), "the end of the process".to_owned())] };
    }
    let output = |extension| std::fs::read_to_string(path.with_extension(extension)).expect("what the program gives");
    let expected = match text.lines().next().and_then(|line| line.strip_prefix("// @throws: ")) {
        Some(_) if release => output("release.out"),
        Some(thrown) => message(thrown),
        None => output("out"),
    };
    Test { program, expected: vec![("the program".to_owned(), expected)] }
}
