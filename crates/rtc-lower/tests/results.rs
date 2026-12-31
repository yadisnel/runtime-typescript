//! The code of `rt:result`: its methods leave no call, a `match` with its arms written
//! there is a branch, and a result that its caller reads is in the frame.

use std::collections::HashMap;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::inst::Region;
use rtc_ir::{Function, Inst, Op, Program};
use rtc_lower::{Options, frames, inline, lower};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
/// The files of `rt:result`, and the name each is imported with.
const LIBRARY: [(&str, &str, &str); 2] = [
    ("rt:result", "rt:result/mod.ts", include_str!("../../../std/result/mod.ts")),
    ("./native.ts", "rt:result/native.ts", include_str!("../../../std/result/native.ts")),
];
/// A function that gives a result, too long to be inlined in its two callers.
const DIGIT: &str = "import { err, ok, type Result } from \"rt:result\";
function digit(text: string, at: number): Result<number, string> {
  let value = 0;
  for (let i = 0; i <= at; i += 1) { value = value * 10 + i; }
  if (at > 2) { return err(`${text} ends at ${at}`); }
  if (value * 3 + at * 7 > 5000 && text.length > at + 2) { return err(`${text} is wide at ${at}`); }
  return ok(value + text.length);
}
export function other(): boolean { return digit(\"other\", 1).isOk(); }
";

/// The function `run` of a program with `body` in it, after its calls are inlined and its objects are placed.
fn run_of(body: &str) -> Function {
    let main = format!("{DIGIT}export function run(at: number): string {{\n{body}\n}}\n");
    let own = std::iter::once(File { name: "main.ts", text: &main });
    let inputs: Vec<File<'_>> = own.chain(LIBRARY.iter().map(|(_, name, text)| File { name, text })).collect();
    let imports = LIBRARY.iter().enumerate().map(|(at, (name, ..))| ((*name).to_owned(), at + 1));
    let imports: HashMap<String, usize> = imports.collect();
    let linked = inputs.iter().map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file: *file, module, imports: imports.clone() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = ["run", "other"].map(|name| (0, name.to_owned())).to_vec();
    let options = rtc_analysis::Options { handlers, ..Default::default() };
    let mut lowered =
        lower(analyze(&checked.program, &options, &Here), &inputs, Options { release: true, ..Options::default() });
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    frames::run(&mut lowered.program);
    function(&lowered.program, "main.ts#run")
}

fn function(program: &Program, name: &str) -> Function {
    let mut functions = program.modules.iter().flat_map(|module| &module.functions);
    functions.find(|function| function.name == name).unwrap_or_else(|| panic!("no {name}")).clone()
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// Checks that `body` calls nothing but `digit`, runs no closure and allocates no object with a shape. A result that is of
/// neither class, which a wider alias may bring, has its field read by a function of the module.
fn costs_nothing(body: &str) {
    let run = run_of(body);
    let text = || insts(&run).map(rtc_ir::printer::print_inst).collect::<Vec<_>>().join("\n");
    for inst in insts(&run) {
        let is_free = match &inst.op {
            Op::Call { function, .. } => function == "main.ts#digit.@placed" || function.contains("#@field."),
            Op::CallIndirect { .. } | Op::CallVirtual { .. } | Op::MakeClosure { .. } => false,
            Op::Alloc { region, .. } => *region == Region::Stack,
            _ => true,
        };
        assert!(is_free, "{}\n\n{}", rtc_ir::printer::print_inst(inst), text());
    }
}

#[test]
fn a_match_with_its_arms_is_a_branch() {
    let body = "return digit(\"a\", at).match({ ok: (v) => `ok ${v}`, err: (e) => `err ${e}` });";
    costs_nothing(body);
    assert!(insts(&run_of(body)).any(|inst| matches!(inst.op, Op::Branch { .. })));
}

#[test]
fn a_question_about_a_result_has_no_call() {
    costs_nothing(
        "const one = digit(\"a\", at);\nreturn one.isOk() ? `${one.value}` : one.isErr() ? one.error : \"\";",
    );
}

#[test]
fn a_fallback_has_no_call() {
    costs_nothing("return `${digit(\"a\", at).unwrapOr(7)}`;");
}

#[test]
fn a_chain_of_methods_makes_its_results_in_the_frame() {
    costs_nothing("return `${digit(\"a\", at).map((v) => v * 2).mapErr((e) => e.length).unwrapOr(7)}`;");
}
