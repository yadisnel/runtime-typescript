//! The preemption points: what polls, what does not, and where.

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify_scheduled;
use rtc_ir::{Op, Program};
use rtc_lower::preempt;

/// `program` with its preemption points; each module is given without its header.
fn scheduled(modules: &[&str]) -> Program {
    let parsed = modules.iter().map(|text| parse(&format!("module m\nfile m.ts\n{text}")).expect("a module"));
    let mut program = Program { modules: parsed.collect(), ..Program::default() };
    preempt::add(&mut program);
    for module in &program.modules {
        assert_eq!(verify_scheduled(module), Ok(()), "{}", print(module));
    }
    program
}

/// The places of the polls: function, block and position.
fn polls(program: &Program) -> Vec<(&str, usize, usize)> {
    let mut out = Vec::new();
    for function in program.modules.iter().flat_map(|m| &m.functions) {
        for (block, data) in function.blocks.iter().enumerate() {
            let places = data.insts.iter().enumerate().filter(|(_, i)| i.op == Op::PreemptCheck);
            out.extend(places.map(|(position, _)| (function.name.as_str(), block, position)));
        }
    }
    out
}

#[test]
fn a_loop_polls_before_it_goes_back() {
    let program = scheduled(&["fn @f(v0: i1) -> void span(m.ts:1:1) {
block0:
    jump block1
block1:
    branch v0, block2, block4
block2:
    branch v0, block2, block3
block3:
    jump block1 span(7:3)
block4:
    return
}"]);
    assert_eq!(polls(&program), [("f", 2, 0), ("f", 3, 0)]);
    assert_eq!(program.modules[0].functions[0].blocks[3].insts[0].span.line, 7);
}

#[test]
fn a_loop_that_an_error_repeats_polls_at_its_start() {
    let program = scheduled(&["declare @g() -> void
fn @f() -> void span(m.ts:1:1) {
block0:
    call @g() unwind block1
    return
block1(v0: ptr):
    call @g() unwind block1
    return
}"]);
    assert_eq!(polls(&program), [("f", 1, 0)]);
}

#[test]
fn a_recursion_polls_at_its_entry_and_other_functions_do_not() {
    let first = "declare @odd(i32) -> void
declare @closed(ptr) -> void
fn @leaf(v0: i32) -> i32 span(m.ts:1:1) {
block0:
    return v0
}
fn @caller(v0: i32) -> void span(m.ts:1:1) {
block0:
    v1 = call @leaf(v0)
    call @odd(v1)
    return
}
fn @itself(v0: i32) -> void span(m.ts:1:1) {
block0:
    call @itself(v0)
    return
}
fn @even(v0: i32) -> void span(m.ts:1:1) {
block0:
    call @odd(v0)
    return
}";
    let second = "declare @even(i32) -> void
fn @odd(v0: i32) -> void span(m.ts:1:1) {
block0:
    call @even(v0)
    return
}";
    assert_eq!(polls(&scheduled(&[first, second])), [("itself", 0, 0), ("even", 0, 0), ("odd", 0, 0)]);
}

#[test]
fn a_call_known_only_at_run_time_can_be_a_recursion() {
    let program = scheduled(&["shape 0 A vtable 0 { }
vtable 0 { m(struct<0>) -> void = @method, n(struct<0>) -> void = abstract }
fn @method(v0: struct<0>) -> void span(m.ts:1:1) {
block0:
    call_virtual v0, 0()
    return
}
fn @through(v0: closure<() -> void>) -> void span(m.ts:1:1) {
block0:
    call_indirect v0()
    return
}
fn @closed(v0: ptr) -> void span(m.ts:1:1) {
block0:
    v1 = make_closure @closed
    call @through(v1)
    return
}
fn @starts(v0: struct<0>) -> void span(m.ts:1:1) {
block0:
    call @method(v0)
    return
}"]);
    assert_eq!(polls(&program), [("method", 0, 0), ("through", 0, 0), ("closed", 0, 0)]);
}

/// The file of the library `file` and one of the program, `m.ts`.
fn with_library(file: &str, text: &str) -> Program {
    let module = parse(&format!("module m\nfile m.ts\nfile \"{file}\"\n{text}")).expect("a module");
    let mut program = Program { modules: vec![module], ..Program::default() };
    preempt::add(&mut program);
    assert_eq!(verify_scheduled(&program.modules[0]), Ok(()), "{}", print(&program.modules[0]));
    program
}

#[test]
fn a_loop_of_the_library_that_runs_nothing_of_the_program_ends_first() {
    let text = "declare @g() -> void
fn @moves(v0: i1) -> void span(\"rt:lang/array.ts\":1:1) {
block0:
    jump block1
block1:
    call @g()
    branch v0, block1, block2 span(\"rt:lang/array.ts\":4:3)
block2:
    return
}
fn @inlined(v0: i1) -> void span(m.ts:1:1) {
block0:
    jump block1
block1:
    branch v0, block1, block2 span(\"rt:lang/array.ts\":4:3)
block2:
    branch v0, block1, block3 span(m.ts:9:1)
block3:
    return
}
fn @again(v0: i1) -> void span(\"rt:lang/array.ts\":1:1) {
block0:
    call @again(v0)
    return
}";
    assert_eq!(polls(&with_library("rt:lang/array.ts", text)), [("inlined", 2, 0)]);
}

#[test]
fn a_loop_of_the_library_that_calls_the_program_polls() {
    let text = |file: &str| {
        format!(
            "fn @each(v0: closure<() -> void>, v1: i1) -> void span(\"{file}\":1:1) {{
block0:
    jump block1
block1:
    call_indirect v0()
    branch v1, block1, block2 span(\"{file}\":4:3)
block2:
    return
}}
fn @inlined(v0: i32, v1: i1) -> void span(m.ts:1:1) {{
block0:
    jump block1
block1:
    v2 = iadd.wrapping v0, v0 span(m.ts:5:5)
    branch v1, block1, block2 span(\"{file}\":4:3)
block2:
    return
}}"
        )
    };
    let polled = |file: &str| polls(&with_library(file, &text(file))).len();
    assert_eq!(polled("rt:lang/array.ts"), 2);
    // Their functions compare the keys while the entries are in motion.
    assert_eq!(polled("rt:collections/structures/table.ts"), 0);
}
