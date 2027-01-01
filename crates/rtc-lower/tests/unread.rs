//! What nothing reads: which calls, objects and writes go, which stay, and what the program gives without them.

mod support;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Function, Op, Program};
use rtc_lower::{Options, async_sm, frames, inline, lower, unread};
use rtc_types::{File, check};
use support::Machine;

/// A value or its error, like the classes of `rt:result`, and a function that gives one and is too long to be inlined.
const RESULT: &str =
    "class Good { readonly ok = true; readonly value: number; constructor(value: number) { this.value = value; } }
class Bad { readonly ok = false; readonly error: string; constructor(error: string) { this.error = error; } }
type Outcome = Good | Bad;
let seen = \"\";
let last: Outcome = new Good(0);
function digit(text: string, at: number): Outcome {
  let value = 0;
  for (let i = 0; i <= at; i += 1) { value = value * 10 + i; }
  if (at > 2) { return new Bad(`${text} ends at ${at}`); }
  if (text.length > 5) { return new Bad(`${text} is long`); }
  if (value * 3 + at * 7 > 5000 && text.length > at + 2) { return new Bad(`${text} is wide at ${at}`); }
  return new Good(value + text.length);
}
export function other(): string { const one = digit(\"other\", 1); return one.ok ? `${one.value}` : one.error; }
";

/// The program with `text` after `RESULT`, and the same without what nothing reads.
fn programs(text: &str) -> (Program, Program) {
    let text = format!("{RESULT}{text}");
    let inputs = [File { name: "main.ts", text: &text }];
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let options = rtc_analysis::Options {
        handlers: ["run", "other"].map(|name| (0, name.to_owned())).to_vec(),
        ..Default::default()
    };
    let build = Options { release: true, ..Options::default() };
    let mut lowered = lower(analyze(&checked.program, &options, &Here), &inputs, build);
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    let mut brief = lowered.program.clone();
    unread::run(&mut brief);
    let mut framed = brief.clone();
    frames::run(&mut framed);
    for module in brief.modules.iter().chain(&framed.modules) {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    (lowered.program, brief)
}

fn function<'p>(program: &'p Program, name: &str) -> &'p Function {
    let mut functions = program.modules.iter().flat_map(|module| &module.functions);
    functions.find(|function| function.name == name).unwrap_or_else(|| panic!("no {name}"))
}

/// The functions of the program that `function` calls.
fn calls(function: &Function) -> Vec<&str> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let names =
        insts.filter_map(|inst| if let Op::Call { function, .. } = &inst.op { Some(&**function) } else { None });
    names.filter(|name| name.starts_with("main.ts#")).collect()
}

/// How many texts `function` joins.
fn joined(function: &Function) -> usize {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    insts.filter(|inst| matches!(&inst.op, Op::CallRuntime { function, .. } if function == "rt_string_concat")).count()
}

/// Checks that both programs give `expected`. Gives the one without what nothing reads.
fn same_result(text: &str, expected: &str) -> Program {
    let (before, after) = programs(text);
    assert_eq!(Machine::new(&before).run("main.ts#run"), Ok(expected.to_owned()));
    assert_eq!(Machine::new(&after).run("main.ts#run"), Ok(expected.to_owned()));
    after
}

/// The only function that `run` calls, which is a version of `digit`.
fn version(program: &Program) -> &Function {
    let calls = calls(function(program, "main.ts#run"));
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].starts_with("main.ts#digit.@brief@"), "{calls:?}");
    function(program, calls[0])
}

#[test]
fn an_error_that_no_caller_reads_is_not_made() {
    let text = "export function run(): string {
  let out = \"\";
  for (let i = 0; i < 4; i += 1) { out += digit(\"ab\", i).ok ? \"y\" : \"n\"; }
  return out;
}
";
    let program = same_result(text, "yyyn");
    assert_eq!(joined(version(&program)), 0);
    assert!(joined(function(&program, "main.ts#digit")) > 0, "another caller reads it");
}

#[test]
fn an_error_that_the_caller_reads_is_made() {
    let text = "export function run(): string {
  const one = digit(\"ab\", 3);
  return one.ok ? \"\" : one.error;
}
";
    let program = same_result(text, "ab ends at 3");
    let run = function(&program, "main.ts#run");
    let made: usize = calls(run).into_iter().map(|name| joined(function(&program, name))).sum();
    assert!(made > 0, "{:?}", calls(run));
}

#[test]
fn a_result_that_is_kept_has_all_its_fields() {
    let text = "export function run(): string {
  last = digit(\"ab\", 3);
  const now = last;
  return now.ok ? \"\" : now.error;
}
";
    let program = same_result(text, "ab ends at 3");
    assert_eq!(calls(function(&program, "main.ts#run")), ["main.ts#digit"]);
}

#[test]
fn a_result_that_is_thrown_has_all_its_fields() {
    let text = "class Failed extends Error {
  readonly why: Outcome;
  constructor(why: Outcome) { super(\"no\"); this.why = why; }
}
export function run(): string {
  try {
    throw new Failed(digit(\"ab\", 3));
  } catch (error) {
    if (!(error instanceof Failed)) { return \"\"; }
    const why = error.why;
    return why.ok ? \"\" : why.error;
  }
}
";
    let (_, program) = programs(text);
    let run = function(&program, "main.ts#run");
    assert!(calls(run).contains(&"main.ts#digit"), "{:?}", calls(run));
}

/// The functions that `run` calls when it drops what `made(1)` gives; `made` is `text`.
fn dropped(text: &str, expected: &str) -> Vec<String> {
    let text = format!("{text}\nexport function run(): string {{ made(1); made(2); return seen; }}\n");
    let program = same_result(&text, expected);
    calls(function(&program, "main.ts#run")).into_iter().map(str::to_owned).collect()
}

/// Statements that make a function too long to be inlined.
fn long() -> String {
    (1..60).map(|step| format!(" n = n * {step} + 1;")).collect::<Vec<_>>().concat()
}

#[test]
fn a_call_that_only_makes_an_object_that_nothing_reads_goes() {
    let text = format!("function made(n: number): Outcome {{{} return new Bad(`${{n}} is no digit`); }}", long());
    assert_eq!(dropped(&text, ""), Vec::<String>::new());
}

#[test]
fn a_call_that_writes_to_what_was_there_before_stays() {
    let text =
        format!("function made(n: number): Outcome {{ seen += `${{n}};`;{} return new Bad(`${{n}}`); }}", long());
    assert_eq!(dropped(&text, "1;2;").len(), 2);
}

#[test]
fn a_call_that_may_throw_stays() {
    let text = format!(
        "function made(n: number): Outcome {{ if (n > 5) {{ throw new Error(\"no\"); }}{} return new Bad(`${{n}}`); }}",
        long()
    );
    assert_eq!(dropped(&text, "").len(), 2);
}

#[test]
fn a_call_that_may_go_on_for_ever_stays() {
    let text = format!(
        "function made(n: number): Outcome {{ while (n < 9) {{ n = n * 2; }}{} return new Bad(`${{n}}`); }}",
        long()
    );
    assert_eq!(dropped(&text, "").len(), 2);
}

#[test]
fn a_call_of_a_function_that_calls_itself_stays() {
    let text = "function made(n: number): Outcome { return n > 9 ? new Bad(`${n} is no digit`) : made(n + 1); }";
    assert_eq!(dropped(text, "").len(), 2);
}

#[test]
fn a_call_with_a_loop_that_never_ends_stays() {
    let forever = ["while (true) { n = n + 1; }", "const top = n; while (top > 5) { n = n + 1; }"];
    for body in forever {
        let text = format!(
            "function made(n: number): Outcome {{ if (n > 5) {{ {body} }}{} return new Bad(`${{n}}`); }}",
            long()
        );
        assert_eq!(dropped(&text, "").len(), 2, "{body}");
    }
}

#[test]
fn a_call_of_functions_that_call_each_other_stays() {
    let text = format!(
        "function made(n: number): Outcome {{{} return n > 9 ? new Bad(`${{n}}`) : other_one(n + 1); }}
function other_one(n: number): Outcome {{{} return n > 9 ? new Bad(`${{n}} is wide`) : made(n + 2); }}",
        long(),
        long()
    );
    assert_eq!(dropped(&text, "").len(), 2);
}

#[test]
fn a_call_of_a_function_that_calls_one_with_a_loop_stays() {
    let text = format!(
        "function made(n: number): Outcome {{{} return ending(n); }}
function ending(n: number): Outcome {{ while (n < 9) {{ n = n * 2; }}{} return new Bad(`${{n}}`); }}",
        long(),
        long()
    );
    assert_eq!(dropped(&text, "").len(), 2);
}

/// What `run` gives in the program of `text` without what nothing reads, when a write to a tuple looks at what it was made as.
fn checked_writes(text: &str) -> Result<String, (String, String)> {
    let (_, mut program) = programs(text);
    async_sm::split(&mut program);
    Machine::new(&program).run("main.ts#run")
}

#[test]
fn a_write_that_a_tuple_may_have_no_room_for_stays() {
    let text = "export function run(): string {
  const made: { pair: [string, number] } = { pair: [\"a\", 1] };
  const open: { pair: [string | number, unknown] } = made;
  open.pair[0] = 1;
  return `${made.pair.length}`;
}
";
    let given = checked_writes(text);
    assert_eq!(given, Err(("rt_cast_fail".to_owned(), "string".to_owned())));
}

#[test]
fn a_call_that_writes_to_such_a_tuple_stays() {
    let text = format!(
        "function write(n: number): void {{
  const made: {{ pair: [string, number] }} = {{ pair: [\"a\", 1] }};
  const open: {{ pair: [string | number, unknown] }} = made;{}
  open.pair[0] = n;
}}
export function run(): string {{ write(1); return \"written\"; }}
",
        long()
    );
    let given = checked_writes(&text);
    assert_eq!(given, Err(("rt_cast_fail".to_owned(), "string".to_owned())));
}
