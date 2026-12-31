//! The numbers of the top level that never change: which reads get one, and which do not.

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Initializers, Program};
use rtc_lower::module_numbers;

/// The text of `modules` after the pass, each given without its header.
fn after(modules: &[&str], initializers: Initializers) -> Vec<String> {
    let parsed = modules.iter().map(|text| parse(&format!("module m\nfile m.ts\n{text}")).expect("a module"));
    let mut program = Program { modules: parsed.collect(), initializers, ..Program::default() };
    module_numbers::run(&mut program);
    for module in &program.modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    program.modules.iter().map(print).collect()
}

fn each(names: &[&str]) -> Initializers {
    Initializers::Each(names.iter().map(|&name| name.to_owned()).collect())
}

/// How many reads of a binding `text` has.
fn reads(text: &str) -> usize {
    text.matches("load_global").count()
}

const READER: &str = "global 0 extern @a: f64
fn @read() -> f64 span(m.ts:1:1) {
block0:
    v0 = load_global 0
    return v0
}";

/// A module that starts with `start`, which is in the function `init`.
fn starting(start: &str) -> String {
    format!("global 0 @a: f64\nglobal 1 @b: f64\nfn @init() -> void span(m.ts:1:1) {{\nblock0:\n{start}\n}}")
}

#[test]
fn a_number_stored_once_at_the_start_is_in_each_place_that_reads_it() {
    let start = starting("    v0 = fconst.f64 48\n    store_global 0, v0\n    return");
    let made = after(&[&start, READER], each(&["init"]));
    assert_eq!(reads(&made[1]), 0, "{}", made[1]);
    assert!(made[1].contains("fconst.f64 48"), "{}", made[1]);
    assert!(made[0].contains("store_global 0"), "a debugger still finds it");
}

#[test]
fn a_number_that_arithmetic_makes_of_others_is_known() {
    let start = starting(
        "    v0 = fconst.f64 6\n    store_global 1, v0\n    v1 = load_global 1\n    v2 = fconst.f64 4
    v3 = fmul v1, v2\n    v4 = fdiv v3, v0\n    v5 = fadd v4, v2\n    v6 = fsub v5, v0\n    store_global 0, v6\n    return",
    );
    let made = after(&[&start, READER], each(&["init"]));
    assert_eq!(made.iter().map(|text| reads(text)).sum::<usize>(), 0, "{made:?}");
    assert!(made[1].contains("fconst.f64 2"), "{}", made[1]);
}

#[test]
fn an_integer_is_known_and_a_boolean_and_other_arithmetic_are_not() {
    let module = "global 0 @a: i32\nglobal 1 @b: i1\nglobal 2 @c: f64
fn @init() -> void span(m.ts:1:1) {
block0:
    v0 = iconst.i32 7
    store_global 0, v0
    v1 = iconst.i1 1
    store_global 1, v1
    v2 = fconst.f64 7
    v3 = fpow v2, v2
    store_global 2, v3
    return
}
fn @read() -> i32 span(m.ts:1:1) {
block0:
    v0 = load_global 0
    v1 = load_global 1
    v2 = load_global 2
    return v0
}";
    let made = after(&[module], each(&["init"]));
    assert_eq!(reads(&made[0]), 2, "{}", made[0]);
    assert!(!made[0].contains("load_global 0"));
}

#[test]
fn a_binding_that_changes_is_read() {
    let start = starting("    v0 = fconst.f64 48\n    store_global 0, v0\n    return");
    let writer = "global 0 extern @a: f64
fn @write(v0: f64) -> void span(m.ts:1:1) {
block0:
    store_global 0, v0
    return
}";
    assert_eq!(reads(&after(&[&start, READER, writer], each(&["init"]))[1]), 1);
}

#[test]
fn a_binding_that_the_start_may_leave_without_a_value_is_read() {
    let start = "global 0 @a: f64
fn @init(v0: i1) -> void span(m.ts:1:1) {
block0:
    branch v0, block1, block2
block1:
    v1 = fconst.f64 48
    store_global 0, v1
    jump block2
block2:
    return
}";
    assert_eq!(reads(&after(&[start, READER], each(&["init"]))[1]), 1);
    let both = start.replace("block2\nblock1", "block1\nblock1");
    assert_eq!(reads(&after(&[&both, READER], each(&["init"]))[1]), 0);
}

#[test]
fn only_the_code_that_starts_the_modules_gives_a_number() {
    let start = starting("    v0 = fconst.f64 48\n    store_global 0, v0\n    return");
    assert_eq!(reads(&after(&[&start, READER], each(&["other"]))[1]), 1);
    let all = "declare @init() -> void
fn @start() -> void span(m.ts:1:1) {
block0:
    call @init()
    return
}";
    let waiting = |name: &str| Initializers::Waiting(name.to_owned());
    assert_eq!(reads(&after(&[&start, READER, all], waiting("start"))[1]), 0);
    assert_eq!(reads(&after(&[&start, READER, all], waiting("read"))[1]), 1);
}
