//! The state machines of the `async` functions (009 FR-004): which functions each one becomes and what its state keeps.

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Initializers, Module, Op, Program, Type};
use rtc_lower::async_sm;

const HEAD: &str = "module \"m\"\nfile \"m.ts\"\n\ndeclare @work(f64) -> promise<f64>\n\n";

/// The module of the functions `text` once they are split, which the verifier accepts.
fn split(text: &str) -> Module {
    let module = parse(&format!("{HEAD}{text}")).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(verify(&module), Ok(()));
    let mut program = Program { modules: vec![module], initializers: Initializers::default() };
    async_sm::split(&mut program);
    let module = program.modules.remove(0);
    assert_eq!(verify(&module), Ok(()), "{}", print(&module));
    module
}

fn names(module: &Module) -> Vec<&str> {
    module.functions.iter().map(|function| function.name.as_str()).collect()
}

/// The types of what the state of the first function keeps, after the number and the promise.
fn kept(module: &Module) -> Vec<Type> {
    module.shapes[0].fields[2..].iter().map(|field| field.ty.clone()).collect()
}

fn count(module: &Module, is: impl Fn(&Op) -> bool) -> usize {
    let blocks = module.functions.iter().flat_map(|function| &function.blocks);
    blocks.flat_map(|block| &block.insts).filter(|inst| is(&inst.op)).count()
}

#[test]
fn a_function_that_never_waits_stays_one_function_without_a_state() {
    let module = split(
        "fn @f(v0: f64) -> promise<f64> async.heap.arena span(m.ts:1:1) {\nblock0:\n    return v0\n}\n\
         fn @g(v0: ptr) -> promise<void> async.arena.arena span(m.ts:2:1) {\nblock0:\n    throw v0\n}\n",
    );
    assert_eq!((names(&module), module.shapes.len()), (vec!["f", "g"], 0));
    assert!(module.functions.iter().all(|function| function.suspends.is_none()));
    assert_eq!(count(&module, |op| matches!(op, Op::PromiseResolve { value: Some(_), .. })), 1);
    assert_eq!(count(&module, |op| matches!(op, Op::PromiseReject { .. })), 1);
    assert_eq!(count(&module, |op| matches!(op, Op::Throw(_))), 0, "the promise takes the error");
}

#[test]
fn the_state_keeps_what_a_wait_needs_later_and_nothing_else() {
    let module = split(
        "fn @f(v0: f64, v1: i64) -> promise<f64> async.heap.arena span(m.ts:1:1) {\nblock0:\n    \
         v2 = fconst.f64 1.0\n    v6 = fadd v0, v2\n    v3 = call @work(v6)\n    suspend v3, block1\nblock1(v4: f64):\n    \
         v5 = fadd v4, v0\n    return v5\n}\n",
    );
    // Neither `v1`, which nothing uses, nor `v6`, which is used up before the wait.
    assert_eq!(names(&module), ["f", "f.@resume"]);
    assert_eq!(kept(&module), [Type::F64, Type::promise(Type::F64)]);
    let regions = |op: &Op| match op {
        Op::Alloc { region, .. } | Op::PromiseNew { region, .. } => Some(region.suffix()),
        _ => None,
    };
    let insts = module.functions[0].blocks.iter().flat_map(|block| &block.insts);
    let regions: Vec<&str> = insts.filter_map(|inst| regions(&inst.op)).collect();
    assert_eq!(regions, ["arena", "heap"], "the state and the promise go where 008 says");
}

#[test]
fn values_that_no_wait_keeps_together_share_a_field() {
    let module = split(
        "fn @f(v0: f64) -> promise<f64> async.heap.heap span(m.ts:1:1) {\nblock0:\n    v1 = call @work(v0)\n    \
         suspend v1, block1\nblock1(v2: f64):\n    v3 = call @work(v2)\n    suspend v3, block2\n\
         block2(v4: f64):\n    return v4\n}\n",
    );
    assert_eq!(kept(&module), [Type::F64, Type::promise(Type::F64)], "the parameter and what each wait waits for");
    assert_eq!(count(&module, |op| matches!(op, Op::PromiseWait { .. })), 2);
}

#[test]
fn a_constant_is_made_again_instead_of_kept() {
    let module = split(
        "fn @f(v0: f64) -> promise<f64> async.heap.heap span(m.ts:1:1) {\nblock0:\n    v1 = fconst.f64 2.0\n    \
         v2 = call @work(v0)\n    suspend v2, block1\nblock1(v3: f64):\n    v4 = fadd v3, v1\n    return v4\n}\n",
    );
    assert_eq!(kept(&module), [Type::F64, Type::promise(Type::F64)], "the parameter alone");
}
