//! The inlined calls (009 T024, FR-010): which go, which stay, and what each function keeps of them. `corpus.rs` runs
//! every program with and without them.

use std::fmt::Write as _;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::{Function, Op, Program};
use rtc_lower::{Options, inline, lower};
use rtc_types::{File, check};

/// The program of these files, whose `main.ts` exports `run`, with its calls inlined.
fn inlined(files: &[(&str, &str)]) -> Program {
    inlined_for(files, Options::default())
}

fn inlined_for(files: &[(&str, &str)], build: Options) -> Program {
    let inputs: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let main = files.iter().position(|(name, _)| *name == "main.ts").expect("a main.ts");
    let options = rtc_analysis::Options { handlers: vec![(main, "run".to_owned())], ..Default::default() };
    let mut lowered = lower(analyze(&checked.program, &options, &Here), &inputs, build);
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    lowered.program
}

fn function<'p>(program: &'p Program, name: &str) -> &'p Function {
    let mut functions = program.modules.iter().flat_map(|module| &module.functions);
    functions.find(|function| function.name == name).unwrap_or_else(|| panic!("no {name}"))
}

/// The functions of the modules of the program itself.
fn names(program: &Program) -> Vec<&str> {
    let functions = program.modules.iter().filter(|m| !m.name.starts_with("rt:")).flat_map(|m| &m.functions);
    functions.map(|function| function.name.as_str()).filter(|name| !name.ends_with("@init")).collect()
}

/// The functions that `function` still calls or makes closures of.
fn named(function: &Function) -> Vec<&str> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let names = insts.filter_map(|inst| match &inst.op {
        Op::Call { function, .. } | Op::MakeClosure { function, .. } => Some(function.as_str()),
        Op::CallIndirect { .. } => Some("a closure"),
        _ => None,
    });
    names.collect()
}

/// The instructions of a chain of `depth` functions, each with two calls of the one before it: those of the largest one,
/// and those of all.
fn chain(depth: usize) -> (usize, usize) {
    let mut text = "function f0(n: number): number { return n + 1; }\n".to_owned();
    for i in 1..depth {
        let before = i - 1;
        writeln!(text, "function f{i}(n: number): number {{ return f{before}(n) + f{before}(n + 1); }}").expect("text");
    }
    let last = depth - 1;
    writeln!(text, "export function run(): number {{ return f{last}(1) + f{last}(2); }}").expect("text");
    let program = inlined(&[("main.ts", &text)]);
    let size = |name: &str| function(&program, name).blocks.iter().map(|block| block.insts.len()).sum::<usize>();
    let sizes: Vec<usize> = names(&program).into_iter().map(size).collect();
    (sizes.iter().copied().max().unwrap_or_default(), sizes.iter().sum())
}

#[test]
fn the_code_of_a_chain_of_calls_grows_with_its_length_alone() {
    let ((_, short), (middle_largest, middle), (long_largest, long)) = (chain(16), chain(32), chain(64));
    assert_eq!(middle_largest, long_largest, "no function takes in more because the chain is longer");
    // Twice as many functions more is twice as much code more, up to where the copies stop.
    let (first, second) = (middle - short, long - middle);
    assert!(second <= 2 * first + long_largest, "{short}, {middle} and {long} instructions");
}

#[test]
fn a_small_call_leaves_the_code_of_its_function() {
    let text = "function add(a: number, b: number): number { return a + b; }\nexport function run(): number {\n  return add(1, 2) + add(3, 4);\n}\n";
    let program = inlined(&[("main.ts", text)]);
    let run = function(&program, "main.ts#run");
    assert_eq!(named(run), Vec::<&str>::new());
    let calls: Vec<_> =
        run.inlined.iter().map(|c| (c.function.as_str(), c.span.line, c.at.line, c.at.column)).collect();
    assert_eq!(calls, [("main.ts#add", 1, 3, 10), ("main.ts#add", 1, 3, 22)]);
    let sums = run.blocks.iter().flat_map(|b| &b.insts).filter(|i| matches!(i.op, Op::Binary { .. }));
    let mut places: Vec<_> = sums.map(|inst| (inst.span.line, inst.span.call)).collect();
    places.sort_unstable();
    assert_eq!(places, [(1, 1), (1, 2), (3, 0)]);
    let variables = run.locals.iter().map(|local| (local.name.as_str(), local.call)).collect::<Vec<_>>();
    assert_eq!(variables, [("a", 1), ("b", 1), ("a", 2), ("b", 2)]);
}

// covers 017/FR-002
#[test]
fn a_development_build_keeps_the_objects_that_the_program_names() {
    let text = "interface User { id: number; name: string }\n\
                function greeting(user: User): string { return `${user.id}: ${user.name}`; }\n\
                export function run(): string { return greeting({ id: 1, name: \"Ada\" }); }\n";
    let run = |release: bool| {
        let program = inlined_for(&[("main.ts", text)], Options { release, ..Options::default() });
        let run = function(&program, "main.ts#run");
        let objects = run.blocks.iter().flat_map(|b| &b.insts).filter(|i| matches!(i.op, Op::Alloc { .. })).count();
        (objects, run.locals.iter().map(|local| (local.name.clone(), local.path.clone(), local.call)).collect())
    };
    assert_eq!(run(false), (1, vec![("user".to_owned(), Vec::<u32>::new(), 1)]));
    assert_eq!(run(true), (0, vec![]));
}

// covers 017/FR-002
#[test]
fn a_closure_in_an_object_that_the_program_names_is_inlined_in_a_development_build() {
    let text = "interface Options { change: (n: number) => number; first: number }\n\
                function changed(options: Options): number { return options.change(options.first); }\n\
                export function run(): number { return changed({ change: (n) => n * 3, first: 2 }); }\n";
    let program = inlined(&[("main.ts", text)]);
    assert!(!named(function(&program, "main.ts#run")).contains(&"a closure"));
}

#[test]
fn small_functions_that_call_each_other_twice_do_not_double_the_code_at_each_level() {
    let level = |n: u32| format!("function f{n}(n: number): number {{ return f{0}(n + 1) + f{0}(n * 2); }}\n", n - 1);
    let levels: String = (1..=20).map(level).collect();
    let text = format!(
        "function f0(n: number): number {{ return n - 3; }}\n{levels}export function run(): number {{ return f20(1); }}\n"
    );
    let program = inlined(&[("main.ts", &text)]);
    let functions = program.modules.iter().flat_map(|module| &module.functions);
    let largest = functions.map(|f| f.blocks.iter().map(|block| block.insts.len()).sum::<usize>()).max();
    assert!(largest.is_some_and(|insts| insts < 2_000), "{largest:?}");
}

#[test]
fn closures_called_twice_inside_one_another_do_not_double_the_code_at_each_level() {
    let body = (0..20).fold("n".to_owned(), |inner, level| format!("twice((v{level}) => v{level} + {inner})"));
    let text = format!(
        "function twice(f: (v: number) => number): number {{ return f(1) + f(2); }}\nexport function run(): number {{ const n = [2].length; return {body}; }}\n"
    );
    let program = inlined(&[("main.ts", &text)]);
    let functions = program.modules.iter().flat_map(|module| &module.functions);
    let largest = functions.map(|f| f.blocks.iter().map(|block| block.insts.len()).sum::<usize>()).max();
    assert!(largest.is_some_and(|insts| insts < 2_000), "{largest:?}");
}

#[test]
fn a_function_called_once_leaves_no_copy() {
    let text = "function outer(n: number): number { return inner(n) * 2; }\nfunction inner(n: number): number { return n + 1; }\nexport function run(): number { return outer(1); }\n";
    let program = inlined(&[("main.ts", text)]);
    assert_eq!(names(&program), ["main.ts#run"]);
    let run = function(&program, "main.ts#run");
    // The call of `inner` was in the code of `outer`.
    let calls: Vec<_> = run.inlined.iter().map(|call| (call.function.as_str(), call.at.call)).collect();
    assert_eq!(calls, [("main.ts#outer", 0), ("main.ts#inner", 1)]);
}

#[test]
fn a_function_that_reaches_itself_keeps_its_calls() {
    let text = "function even(n: number): boolean { return n === 0 || odd(n - 1); }\nfunction odd(n: number): boolean { return n !== 0 && even(n - 1); }\nexport function run(): boolean { return even(4); }\n";
    let program = inlined(&[("main.ts", text)]);
    assert_eq!(named(function(&program, "main.ts#run")), ["main.ts#even"]);
    assert_eq!(named(function(&program, "main.ts#even")), ["main.ts#odd"]);
}

#[test]
fn a_closure_given_to_the_library_is_inlined_with_the_function_that_calls_it() {
    let text = "export function run(): number {\n  const by = [2].length;\n  let sum = 0;\n  [1, 2].map((x) => x * by).forEach((x, i) => { sum += x + i; });\n  return sum;\n}\n";
    let program = inlined(&[("main.ts", text)]);
    let run = function(&program, "main.ts#run");
    assert_eq!(named(run), Vec::<&str>::new());
    assert_eq!(names(&program), ["main.ts#run"]);
}

#[test]
fn a_function_of_another_module_brings_its_file() {
    let other = "let count = 0;\nexport class Counter { value = count; }\nexport function next(): Counter { count += 1; return new Counter(); }\n";
    let main =
        "import { next } from \"./other.ts\";\nexport function run(): number { return next().value + next().value; }\n";
    let program = inlined(&[("other.ts", other), ("main.ts", main)]);
    let module = program.modules.iter().find(|module| module.name == "main.ts").expect("the module");
    assert_eq!(module.files, ["main.ts", "other.ts"]);
    assert!(module.globals.iter().any(|global| global.name == "other.ts#count" && global.external));
    let run = function(&program, "main.ts#run");
    assert!(!named(run).contains(&"other.ts#next"));
    assert_eq!(run.inlined[0].span.file, 1);
}

#[test]
fn an_error_of_inlined_code_goes_where_that_of_the_call_did() {
    let text = "function f(n: number): number { if (n > 1) { throw new Error(\"n\"); } return n; }\nexport function run(): number {\n  try { return f(1) + f(2); } catch { return 0; }\n}\n";
    let program = inlined(&[("main.ts", text)]);
    let run = function(&program, "main.ts#run");
    let throws: Vec<_> = run.blocks.iter().flat_map(|b| &b.insts).filter(|i| matches!(i.op, Op::Throw(_))).collect();
    assert_eq!(throws.len(), 2);
    assert!(throws.iter().all(|inst| inst.unwind.is_some() && inst.span.call > 0));
}

#[test]
fn a_function_that_waits_keeps_its_call() {
    let text = "async function later(): Promise<number> { return 1; }\nexport async function run(): Promise<number> { return await later(); }\n";
    let program = inlined(&[("main.ts", text)]);
    assert_eq!(named(function(&program, "main.ts#run")), ["main.ts#later"]);
}
