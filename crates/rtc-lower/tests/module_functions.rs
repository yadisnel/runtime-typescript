//! The functions that a binding of the top level always holds: which calls name one, and which do not.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Function, Op, Program};
use rtc_lower::{Options, inline, lower, module_functions};
use rtc_types::{File, check};

/// The program of `files`, whose `main.ts` exports `run`, after the pass, and after `inline` with `is_inlined`.
fn after(files: &[(&str, &str)], is_inlined: bool) -> Program {
    let inputs: Vec<File<'_>> = files.iter().map(|(name, text)| File { name, text }).collect();
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let main = files.iter().position(|(name, _)| *name == "main.ts").expect("a main.ts");
    let options = rtc_analysis::Options { handlers: vec![(main, "run".to_owned())], ..Default::default() };
    let build = Options { release: true, ..Options::default() };
    let mut lowered = lower(analyze(&checked.program, &options, &Here), &inputs, build);
    assert_eq!(lowered.unsupported, []);
    module_functions::run(&mut lowered.program, &mut lowered.inlined);
    if is_inlined {
        inline::run(&mut lowered.program, &lowered.inlined);
    }
    for module in &lowered.program.modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    lowered.program
}

/// What the function `run` of `main.ts` calls: the names, and `a closure` for a call that goes through one.
fn called(program: &Program) -> Vec<&str> {
    let mut functions = program.modules.iter().flat_map(|module| &module.functions);
    let run: &Function = functions.find(|function| function.name == "main.ts#run").expect("the function run");
    let calls = run.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| match &inst.op {
        Op::Call { function, .. } => Some(function.as_str()),
        Op::CallIndirect { .. } => Some("a closure"),
        _ => None,
    });
    calls.collect()
}

/// A body that is too long to be inlined, over `n`.
fn long() -> String {
    let steps = (1..60).map(|step| format!(" n = n * {step} + 1;")).collect::<Vec<_>>().concat();
    format!("{{{steps} return n; }}")
}

#[test]
fn a_constant_that_holds_a_function_is_called_by_its_name() {
    let text = format!(
        "const grow = (n: number): number => {};\nexport function run(): number {{ return grow(1) + grow(2); }}\n",
        long()
    );
    let program = after(&[("main.ts", &text)], false);
    assert_eq!(called(&program), ["main.ts#@init.@arrow", "main.ts#@init.@arrow"]);
}

#[test]
fn a_member_of_a_function_of_another_module_is_called_by_its_name() {
    let other = format!(
        "export function size(n: number): number {{ return n; }}\nsize.grown = (n: number): number => {};\n",
        long()
    );
    let main = "import { size } from \"./other.ts\";\nexport function run(): number { return size.grown(3); }\n";
    let program = after(&[("other.ts", &other), ("main.ts", main)], false);
    assert_eq!(called(&program), ["other.ts#@init.@arrow"]);
}

#[test]
fn a_small_one_leaves_no_call() {
    let other = "export const twice = (n: number, times: number = 2): number => n * times;\n";
    let main = "import { twice } from \"./other.ts\";\nexport function run(): number { return twice(3) + twice(4); }\n";
    let program = after(&[("other.ts", other), ("main.ts", main)], true);
    assert_eq!(called(&program), Vec::<&str>::new());
}

#[test]
fn a_variable_that_gets_another_function_is_called_through_its_value() {
    let text = "let pick = (n: number): number => n + 1;\n\
                export function run(): number { pick = (n) => n + 2; return pick(1); }\n";
    assert_eq!(called(&after(&[("main.ts", text)], false)), ["a closure"]);
}

#[test]
fn a_function_that_captures_something_is_called_through_its_value() {
    let text = "function adder(by: number): (n: number) => number { return (n) => n + by; }\n\
                const add = adder([1, 2].length);\n\
                export function run(): number { return add(1); }\n";
    assert_eq!(called(&after(&[("main.ts", text)], false)), ["a closure"]);
}

#[test]
fn a_function_that_one_path_alone_gives_is_called_through_its_value() {
    let text = "const pick = [1, 2].length > 1 ? (n: number): number => n + 1 : (n: number): number => n + 2;\n\
                export function run(): number { return pick(1); }\n";
    assert_eq!(called(&after(&[("main.ts", text)], false)), ["a closure"]);
}

#[test]
fn a_function_read_as_a_value_stays_in_its_binding() {
    let text = format!(
        "const grow = (n: number): number => {};\nexport function run(): number {{ return grow(1) + [1].map(grow).length; }}\n",
        long()
    );
    let program = after(&[("main.ts", &text)], false);
    assert!(called(&program).contains(&"main.ts#@init.@arrow"));
    let insts = program.modules.iter().flat_map(|m| &m.functions).flat_map(|f| &f.blocks).flat_map(|b| &b.insts);
    let of_binding = |op: &Op| matches!(op, Op::LoadGlobal(_) | Op::StoreGlobal { .. });
    assert!(insts.filter(|inst| of_binding(&inst.op)).count() >= 2, "it is stored, and read once");
}
