//! The objects that nothing keeps (009 T035, FR-021): which go in a frame, which stay where 008 put them, and what the
//! program gives with them there. The interpreter empties the object of a place when another one takes it.

mod support;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::inst::Region;
use rtc_ir::{Function, Op, Program};
use rtc_lower::{Options, frames, inline, lower};
use rtc_types::{File, check};
use support::Machine;

/// A value or its error, like the classes of `rt:result`, and a function that gives one, with two callers and too long to be inlined.
const RESULT: &str =
    "class Good { readonly ok = true; readonly value: number; constructor(value: number) { this.value = value; } }
class Bad { readonly ok = false; readonly error: string; constructor(error: string) { this.error = error; } }
type Outcome = Good | Bad;
function digit(text: string, at: number): Outcome {
  let value = 0;
  for (let i = 0; i <= at; i += 1) { value = value * 10 + i; }
  if (at > 2) { return new Bad(`${text} ends at ${at}`); }
  if (text.length > 5) { return new Bad(`${text} is long`); }
  if (value * 3 + at * 7 > 5000 && text.length > at + 2) { return new Bad(`${text} is wide at ${at}`); }
  return new Good(value + text.length);
}
export function other(): number { const one = digit(\"other\", 1); return one.ok ? one.value : 0; }
";

/// The program with `text` after `RESULT`, and the same with the objects that nothing keeps in the frames.
fn programs(text: &str) -> (Program, Program) {
    let text = format!("{RESULT}{text}");
    let inputs = [File { name: "main.ts", text: &text }];
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let options = rtc_analysis::Options {
        handlers: ["run", "other"].map(|name| (0, name.to_owned())).to_vec(),
        ..Default::default()
    };
    let mut lowered = lower(analyze(&checked.program, &options, &Here), &inputs, Options::default());
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    let mut framed = lowered.program.clone();
    frames::run(&mut framed);
    for module in &framed.modules {
        assert_eq!(rtc_ir::verify::verify(module), Ok(()), "{}", rtc_ir::printer::print(module));
    }
    (lowered.program, framed)
}

fn function<'p>(program: &'p Program, name: &str) -> &'p Function {
    let mut functions = program.modules.iter().flat_map(|module| &module.functions);
    functions.find(|function| function.name == name).unwrap_or_else(|| panic!("no {name}"))
}

/// Where `function` makes its objects, in the order of its code.
fn regions(function: &Function) -> Vec<Region> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    insts.filter_map(|inst| if let Op::Alloc { region, .. } = &inst.op { Some(*region) } else { None }).collect()
}

/// The functions of the program itself that `function` calls.
fn calls(function: &Function) -> Vec<&str> {
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let names =
        insts.filter_map(|inst| if let Op::Call { function, .. } = &inst.op { Some(&**function) } else { None });
    names.filter(|name| name.starts_with("main.ts#")).collect()
}

/// Checks that both programs give the same. Gives the one with its objects in the frames.
fn same_result(text: &str, expected: &str) -> Program {
    let (before, after) = programs(text);
    assert_eq!(Machine::new(&before).run("main.ts#run"), Ok(expected.to_owned()));
    assert_eq!(Machine::new(&after).run("main.ts#run"), Ok(expected.to_owned()));
    after
}

const PLACED: &str = "main.ts#digit.@placed";

#[test]
fn a_result_that_its_caller_reads_is_in_the_frame_of_the_caller() {
    let text = "export function run(): string {
  let out = \"\";
  for (let i = 0; i < 4; i += 1) {
    const one = digit(\"ab\", i);
    out += one.ok ? `${one.value};` : `${one.error};`;
  }
  return out;
}
";
    let program = same_result(text, "2;3;14;ab ends at 3;");
    assert_eq!(calls(function(&program, "main.ts#run")), [PLACED]);
    assert_eq!(regions(function(&program, PLACED)), [Region::Place; 4]);
}

#[test]
fn a_long_function_has_no_second_version() {
    let steps: Vec<String> =
        (0..1_500).map(|i| format!("  if (at === {i}) {{ value += text.length * {i}; }}\n")).collect();
    let steps = steps.concat();
    let text = format!(
        "function long(text: string, at: number): Outcome {{\n  let value = 0;\n{steps}  return value > 9 ? new Bad(text) : new Good(value);\n}}
export function run(): string {{
  const one = long(\"ab\", 3);
  const two = long(\"ab\", 8);
  return `${{one.ok ? one.value : one.error}};${{two.ok ? two.value : two.error}}`;
}}
"
    );
    let (_, after) = programs(&text);
    assert_eq!(calls(function(&after, "main.ts#run")), ["main.ts#long"; 2]);
}

#[test]
fn a_result_that_a_list_keeps_stays_where_it_was() {
    let text = "export function run(): string {
  const all: Outcome[] = [];
  for (let i = 0; i < 4; i += 1) { all.push(digit(\"ab\", i)); }
  let out = \"\";
  for (const one of all) { out += one.ok ? `${one.value};` : `${one.error};`; }
  return out;
}
";
    let program = same_result(text, "2;3;14;ab ends at 3;");
    assert_eq!(calls(function(&program, "main.ts#run")), ["main.ts#digit"]);
    assert!(!regions(function(&program, "main.ts#digit")).contains(&Region::Place));
}

#[test]
fn a_result_that_is_read_after_the_next_one_stays_where_it_was() {
    let text = "export function run(): string {
  let last = digit(\"a\", 0);
  let out = \"\";
  for (let i = 1; i < 4; i += 1) {
    const next = digit(\"ab\", i);
    out += last.ok ? `${last.value};` : `${last.error};`;
    last = next;
  }
  return out + (last.ok ? \"good\" : last.error);
}
";
    let program = same_result(text, "1;3;14;ab ends at 3");
    assert!(calls(function(&program, "main.ts#run")).contains(&"main.ts#digit"));
}

#[test]
fn a_function_that_returns_the_result_of_another_gives_it_its_place() {
    let text = "function twice(text: string, at: number): Outcome {
  let first = 0;
  for (let i = 0; i < at; i += 1) { first += i * at; }
  if (first > 100) { return new Bad(\"too much\"); }
  if (first > 90 && text.length > at * 3 + 1) { return new Bad(`${text} is long for ${at}`); }
  if (first > 80 && text.length < at - 6) { return new Bad(`${text} is short for ${at}`); }
  return digit(text, at);
}
export function run(): string {
  let out = \"\";
  for (let i = 1; i < 9; i += 2) {
    const one = twice(\"abc\", i);
    out += one.ok ? `${one.value};` : `${one.error};`;
  }
  const last = twice(\"abc\", 1);
  return out + last.ok;
}
";
    let program = same_result(text, "4;abc ends at 3;abc ends at 5;too much;true");
    assert_eq!(calls(function(&program, "main.ts#run")), ["main.ts#twice.@placed"; 2]);
    assert_eq!(calls(function(&program, "main.ts#twice.@placed")), [PLACED]);
}

#[test]
fn a_function_that_reaches_itself_gives_its_place_on() {
    let text = "function down(n: number): Outcome {
  if (n === 0) { return new Good(7); }
  const below = down(n - 1);
  if (below.ok && below.value > 9) { return new Bad(`${below.value} at ${n}`); }
  return below.ok ? new Good(below.value + 1) : below;
}
export function run(): string {
  const one = down(2);
  const other = down(5);
  return `${one.ok ? one.value : one.error} ${other.ok ? other.value : other.error}`;
}
";
    let program = same_result(text, "9 10 at 4");
    assert!(calls(function(&program, "main.ts#run")).iter().all(|name| *name == "main.ts#down.@placed"));
}
