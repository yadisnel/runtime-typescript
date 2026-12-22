//! The control of the stack (005 T016, FR-018): the functions of a recursion look at it first, and the others do not.

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::{verify, verify_scheduled};
use rtc_ir::{Initializers, Op, Program};
use rtc_lower::{preempt, stack_check};

const FIRST: &str = "module a
file a.ts
declare @odd(i32) -> void
fn @leaf(v0: i32) -> i32 span(a.ts:1:1) {
block0:
    return v0
}
fn @even(v0: i32) -> void span(a.ts:4:1) {
block0:
    v1 = call @leaf(v0) span(a.ts:5:3)
    call @odd(v1) span(a.ts:6:3)
    return
}
";
const SECOND: &str = "module b
file b.ts
declare @even(i32) -> void
fn @odd(v0: i32) -> void span(b.ts:1:1) {
block0:
    call @even(v0)
    return
}
";
const THIRD: &str = "module c
file c.ts
declare @leaf(i32) -> i32
fn @caller(v0: i32) -> i32 span(c.ts:1:1) {
block0:
    v1 = call @leaf(v0)
    return v1
}
";

fn is_check(op: &Op) -> bool {
    matches!(op, Op::CallRuntime { function, .. } if function == "rt_stack_check")
}

#[test]
fn the_functions_of_a_recursion_look_at_the_stack_first() {
    let modules = [FIRST, SECOND, THIRD].map(|text| parse(text).expect("a module")).to_vec();
    let mut program = Program { modules, initializers: Initializers::default() };
    preempt::add(&mut program);
    stack_check::add(&mut program);
    let mut checked = Vec::new();
    for module in &program.modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
        assert_eq!(verify_scheduled(module), Ok(()), "{}", print(module));
        for function in &module.functions {
            let insts: Vec<_> = function.blocks.iter().flat_map(|block| &block.insts).collect();
            if is_check(&insts[0].op) {
                assert_eq!(insts[0].span, function.span);
                checked.push(function.name.as_str());
            }
            assert!(!insts[1..].iter().any(|inst| is_check(&inst.op)), "{}", function.name);
        }
    }
    assert_eq!(checked, ["even", "odd"]);
    let declared: Vec<bool> =
        program.modules.iter().map(|module| module.runtime_function("rt_stack_check").is_some()).collect();
    assert_eq!(declared, [true, true, false]);
}
