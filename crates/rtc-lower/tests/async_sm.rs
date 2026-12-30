//! The state machines of the `async` functions and of the generators (009 FR-004, FR-006): which functions each one becomes and what its state keeps.

use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;
use rtc_ir::{Module, Op, Program, Type};
use rtc_lower::async_sm;

const HEAD: &str = "module \"m\"\nfile \"m.ts\"\n\ndeclare @work(f64) -> promise<f64>\n\n";

/// The module of the functions `text` once they are split, which the verifier accepts.
fn split(text: &str) -> Module {
    let module = parse(&format!("{HEAD}{text}")).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(verify(&module), Ok(()));
    let mut program = Program { modules: vec![module], ..Program::default() };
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

#[test]
fn a_loop_keeps_what_its_next_turns_need() {
    let module = split(
        "fn @f(v0: i64, v1: f64) -> promise<f64> async.heap.heap span(m.ts:1:1) {\nblock0:\n    v2 = iconst.i64 0\n    \
         v3 = fconst.f64 0.0\n    jump block1(v2, v3)\nblock1(v4: i64, v5: f64):\n    v6 = icmp.slt v4, v0\n    \
         branch v6, block2, block4\nblock2:\n    v7 = call @work(v1)\n    suspend v7, block3\nblock3(v8: f64):\n    \
         v9 = fadd v5, v8\n    v10 = iconst.i64 1\n    v11 = iadd.wrapping v4, v10\n    jump block1(v11, v9)\nblock4:\n    \
         return v5\n}\n",
    );
    let mut kept = kept(&module);
    let promise = kept.iter().position(|ty| *ty == Type::promise(Type::F64)).expect("what it waits for");
    kept.remove(promise);
    // The limit, the argument, the count and the total: all of them are read after the wait.
    assert_eq!(kept.iter().filter(|ty| **ty == Type::I64).count(), 2);
    assert_eq!(kept.iter().filter(|ty| **ty == Type::F64).count(), 2);
    assert_eq!(kept.len(), 4);
}

#[test]
fn a_wait_keeps_what_only_its_error_needs() {
    let module = split(
        "fn @f(v0: f64, v1: i32) -> promise<f64> async.heap.heap span(m.ts:1:1) {\nblock0:\n    v2 = call @work(v0)\n    \
         suspend v2, block1 unwind block2\nblock1(v3: f64):\n    return v3\nblock2(v4: ptr):\n    \
         v5 = sitof.f64 v1\n    return v5\n}\n",
    );
    assert!(kept(&module).contains(&Type::I32), "{}", print(&module));
}

/// The fields of the state of the first function.
fn fields(module: &Module) -> Vec<(&str, Type)> {
    module.shapes[0].fields.iter().map(|field| (field.name.as_str(), field.ty.clone())).collect()
}

#[test]
fn a_generator_gives_the_function_that_goes_on_with_it() {
    let module = split(
        "fn @f(v0: f64, v1: f64) -> closure<(f64) -> f64> generator.arena span(m.ts:1:1) {\nblock0:\n    \
         v2 = fadd v0, v1\n    begin block1\nblock1(v3: f64):\n    yield v2, block2\nblock2(v4: f64):\n    \
         v5 = fadd v4, v2\n    return v5\n}\n",
    );
    assert_eq!(names(&module), ["f", "f.@resume"]);
    // What `v2` is made of is used up before the generator begins.
    assert_eq!(fields(&module), [("state", Type::I32), ("value0", Type::F64)]);
    let [f, resume] = module.functions.as_slice() else { panic!("two functions") };
    let ends = f.blocks.iter().flat_map(|block| &block.insts).filter(|inst| inst.op.is_terminator()).count();
    assert_eq!(ends, 2, "the code before `begin` runs through: {}", print(&module));
    assert_eq!((resume.params.len(), &resume.ret), (2, &Type::F64));
    assert_eq!(count(&module, |op| matches!(op, Op::MakeClosure { function, .. } if function == "f.@resume")), 1);
    assert_eq!(count(&module, |op| matches!(op, Op::PromiseNew { .. })), 0);
}

#[test]
fn a_generator_that_waits_keeps_the_arguments_of_the_call_that_goes_on_with_it() {
    let module = split(
        "fn @f(v0: f64) -> closure<(f64, closure<(f64) -> void>) -> void> generator.heap span(m.ts:1:1) {\n\
         block0:\n    begin block1\nblock1(v1: f64, v2: closure<(f64) -> void>):\n    v3 = fadd v0, v1\n    \
         v4 = call @work(v3)\n    suspend v4, block2\nblock2(v5: f64):\n    yield v5 to v2, block3\n\
         block3(v6: f64, v7: closure<(f64) -> void>):\n    return\n}\n",
    );
    assert_eq!(names(&module), ["f", "f.@next", "f.@resume"]);
    let kept: Vec<&str> = fields(&module).iter().map(|(name, _)| *name).collect();
    // The promise is null: whoever looks for the function that waits for this one reads it.
    assert_eq!(kept[..4], ["state", "promise", "argument0", "argument1"]);
    let rets: Vec<&Type> = module.functions[1..].iter().map(|function| &function.ret).collect();
    assert_eq!(rets, [&Type::Void, &Type::Void]);
    // The rejection of the promise leaves the function: nothing in this one takes it.
    assert_eq!(count(&module, |op| matches!(op, Op::Throw(_))), 1);
    assert_eq!(count(&module, |op| matches!(op, Op::CallIndirect { .. })), 1);
}

#[test]
fn a_generator_that_never_begins_is_a_plain_function() {
    let module =
        split("fn @f(v0: ptr) -> closure<() -> void> generator.heap span(m.ts:1:1) {\nblock0:\n    throw v0\n}\n");
    assert_eq!((names(&module), module.shapes.len()), (vec!["f"], 0));
    assert_eq!(count(&module, |op| matches!(op, Op::Throw(_))), 1);
}
