//! The questions about the shape of an object: the code asks an object that it was given, whatever its type says, and
//! does not ask one that it has just made or has asked already.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::inst::UnaryOp;
use rtc_ir::{Function, Op, Program};
use rtc_lower::{Options, inline, lower};
use rtc_types::{File, check};

/// The types, and a function that makes an object of each one: the code of a type that no object has only throws.
const TYPES: &str = "interface Point { x: number; y: number }\ninterface Text { x: string }\n\
    export function made(): [{ p: Point }, Text] { return [{ p: { x: 1, y: 2 } }, { x: \"a\" }]; }\n";

fn lowered(text: &str) -> Program {
    let text = format!("{TYPES}{text}");
    let inputs = [File { name: "main.ts", text: &text }];
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let options =
        rtc_analysis::Options { handlers: vec![(0, "run".to_owned()), (0, "made".to_owned())], ..Default::default() };
    let build = Options { release: true, ..Options::default() };
    let mut lowered = lower(analyze(&checked.program, &options, &Here), &inputs, build);
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    lowered.program
}

/// The code of `run`, in the program `text`.
fn run(text: &str) -> Function {
    let functions = lowered(text).modules.into_iter().flat_map(|module| module.functions);
    functions.into_iter().find(|function| function.name == "main.ts#run").expect("the function")
}

/// How many questions about shapes `run` has, with the code of `text`.
fn asked(text: &str) -> usize {
    run(text)
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst.op, Op::InstanceOf { .. }))
        .count()
}

/// How many branches `run` has, with the code of `text`.
fn branches(text: &str) -> usize {
    run(text).blocks.iter().flat_map(|block| &block.insts).filter(|inst| matches!(inst.op, Op::Branch { .. })).count()
}

/// How many integers `run` compares, with the code of `text`: the tag of a union is one.
fn compared(text: &str) -> usize {
    run(text).blocks.iter().flat_map(|block| &block.insts).filter(|inst| matches!(inst.op, Op::Icmp { .. })).count()
}

/// How many times `run` asks a union for its member, in a branch or in a switch.
fn members(text: &str) -> usize {
    let is_tag = |op: &Op| matches!(op, Op::Unary { op: UnaryOp::UnionTag, .. });
    run(text).blocks.iter().flat_map(|block| &block.insts).filter(|inst| is_tag(&inst.op)).count()
}

/// Seven types with a method each, whose text a function asks for, and an object of each one.
fn many(ask: &str) -> String {
    let types: Vec<String> =
        (0..7).map(|n| format!("class T{n} {{ k{n} = {n}; name{n}(): string {{ return \"t\"; }} }}\n")).collect();
    let types = types.concat();
    let made: Vec<String> = (0..7).map(|n| format!("new T{n}()")).collect();
    let made = made.join(", ");
    format!("{types}export const all: object[] = [{made}];\nexport function run(given: object): string[] {{ {ask} }}")
}

/// How many instructions of `text` are of the kind that `is_one` tells, in the functions that give the names of the
/// properties of an object.
fn in_keys(text: &str, is_one: fn(&Op) -> bool) -> usize {
    let functions = lowered(text).modules.into_iter().flat_map(|m| m.functions).filter(|f| f.name.contains("#@keys."));
    functions.flat_map(|f| f.blocks).flat_map(|b| b.insts).filter(|inst| is_one(&inst.op)).count()
}

#[test]
fn an_object_of_one_of_many_shapes_is_asked_once_for_its_place() {
    let text = many("return Object.keys(given);");
    assert!(in_keys(&text, |op| matches!(op, Op::ShapeIndex { .. })) > 0);
    assert_eq!(in_keys(&text, |op| matches!(op, Op::InstanceOf { .. })), 0);
}

#[test]
fn the_place_of_an_object_just_made_is_known() {
    let text = many("return Object.keys(new T3());");
    let run = run(&text);
    let asked = run.blocks.iter().flat_map(|b| &b.insts).any(|i| matches!(i.op, Op::ShapeIndex { .. }));
    assert!(!asked);
}

#[test]
fn an_object_just_made_is_not_asked() {
    assert_eq!(asked("export function run(): number { const p: Point = { x: 1, y: 2 }; return p.x + p.y; }"), 0);
}

#[test]
fn an_object_that_comes_from_outside_is_asked_once() {
    let once = asked("export function run(p: Point): number { return p.x; }");
    assert!(once > 0, "its type does not tell its shape");
    assert_eq!(asked("export function run(p: Point): number { return p.x + p.y * p.x; }"), once);
}

/// How many questions `run`, with two objects and a number, has with the code `body`.
fn asked_of_two(body: &str) -> usize {
    asked(&format!("export function run(p: Point, q: Point, n: number): number {{ let sum = 0; {body} return sum; }}"))
}

#[test]
fn an_object_that_every_path_has_asked_is_not_asked_again() {
    let paths = "if (n > 1) { sum = p.x; } else { sum = p.y; }";
    let before = asked_of_two(paths);
    assert!(before > 0);
    assert_eq!(asked_of_two(&format!("{paths} sum += p.x;")), before);
    let one = "if (n > 1) { sum = p.x; }";
    assert!(asked_of_two(&format!("{one} sum += p.x;")) > asked_of_two(one), "the other path does not ask");
}

#[test]
fn an_object_asked_before_a_loop_is_not_asked_in_it() {
    let before = asked_of_two("sum = p.x;");
    assert_eq!(asked_of_two("sum = p.x; for (let i = 0; i < n; i++) { sum += p.y; }"), before);
}

#[test]
fn an_object_that_each_path_gives_after_it_was_asked_is_not_asked_again() {
    let before = asked_of_two("sum = p.x + q.x;");
    assert_eq!(asked_of_two("sum = p.x + q.x; const one = n > 1 ? p : q; sum += one.y;"), before);
    let one = asked_of_two("sum = p.x;");
    assert!(asked_of_two("sum = p.x; const one = n > 1 ? p : q; sum += one.y;") > one, "nobody asked the other one");
}

#[test]
fn an_object_of_a_field_is_asked_each_time_that_it_is_read() {
    let of = |body: &str| asked(&format!("export function run(of: {{ p: Point }}): number {{ {body} }}"));
    let (one, two) = (of("return of.p.x;"), of("return of.p.x + of.p.y;"));
    assert!(two > one, "another object may be there the second time: {one} and {two}");
}

#[test]
fn a_variable_with_another_object_on_some_path_is_asked() {
    let text = |other: &str| {
        format!(
            "export function run(given: Point, n: number): number {{\n  let p: Point = {{ x: 1, y: 2 }};\n  \
             if (n > 1) p = {other};\n  return p.x;\n}}"
        )
    };
    assert_eq!(asked(&text("{ x: n, y: 3 }")), 0, "both are new");
    assert!(asked(&text("given")) > 0);
}

#[test]
fn an_object_that_a_loop_changes_for_another_one_is_asked_in_it() {
    let text = "export function run(all: Point[]): number {\n  let last: Point = { x: 1, y: 2 };\n  let sum = 0;\n  \
                for (const one of all) { sum += last.x; last = one; }\n  return sum;\n}";
    assert!(asked(text) > 0, "the first turn has the new one, and the others have those of the list");
}

#[test]
fn an_object_of_another_type_leaves_its_field_unread() {
    let text = "export function run(p: Point | Text): number { return typeof p.x === \"number\" ? p.x : p.x.length; }";
    assert!(asked(text) > 0);
}

#[test]
fn a_union_that_said_what_it_holds_is_not_asked_again() {
    let text = "export function run(n: number | null): number { return n === null ? -1 : n; }";
    assert_eq!((members(text) > 0, branches(text)), (true, 1), "the test of the program alone");
    let text = "export function run(n: number | null): number { if (n !== null) { return n + n * n; } return 0; }";
    assert_eq!(branches(text), 1);
}

#[test]
fn a_union_that_said_what_it_holds_before_a_loop_is_not_asked_in_it() {
    let text = |body: &str| {
        format!(
            "export function run(u: string | number, n: number): number {{\n  if (typeof u !== \"number\") return 0;\n  \
             let sum = 0;\n  for (let i = 0; i < n; i++) {{ {body} }}\n  return sum;\n}}"
        )
    };
    assert_eq!(compared(&text("if (typeof u === \"number\") sum += 1;")), 1, "the question before the loop alone");
}

#[test]
fn a_union_that_another_value_may_replace_is_asked_again() {
    let text = "export function run(all: (number | null)[]): number {\n  let last: number | null = 1;\n  let sum = 0;\n  \
                for (const one of all) { if (last !== null) sum += last; last = one; }\n  return sum;\n}";
    let once = "export function run(last: number | null, all: (number | null)[]): number {\n  let sum = 0;\n  \
                for (const one of all) { if (last !== null) sum += last; }\n  return sum;\n}";
    assert!(members(text) > 0 && members(once) > 0);
}
