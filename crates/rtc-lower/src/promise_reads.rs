//! Promises shown as others: a `Promise<A>` goes where a `Promise<A | B>` is asked for and is still the same
//! object, so its value stays as it was made. A read of a type of promise that others are shown as becomes a call of a
//! function that looks at the header and converts the value.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use rtc_analysis::parallel::Workers;
use rtc_ir::inst::{ConvertOp, UnaryOp};
use rtc_ir::{Declaration, Function, Module, Op, Program, Signature, Type};

use crate::async_sm::{each_module, types_of};
use crate::body::Body;
use crate::shown::{Conversion, Step, Text, conversions, declare_calls, steps};

/// What the names of the functions that convert a value have after that of their module. Each takes the promise and
/// gives its value as one of the other promise.
pub(crate) const CONVERTS: &str = "#@settled.";

/// Changes the reads of `program`, with `workers`.
pub(crate) fn change(program: &mut Program, workers: &dyn Workers) {
    let conversions = conversions(program, CONVERTS);
    let made = made_in_all(&program.modules, workers);
    let steps = conversions.keys().map(|shown| (shown.clone(), steps(shown, &conversions, &made)));
    let steps: BTreeMap<Text, Vec<Step<'_>>> = steps.filter(|(_, steps)| !steps.is_empty()).collect();
    let mut readers = Vec::new();
    let mut names = BTreeMap::new();
    for (shown, steps) in &steps {
        // From the last step, which reads a promise that is what it is shown as.
        let mut next = None;
        for step in steps.iter().rev() {
            let module = &program.modules[step.conversion.module];
            let name = format!("{}#@read.{}", module.name, readers.len());
            readers.push((step.conversion.module, reader(name.clone(), step, next.take())));
            next = Some(name);
        }
        names.extend(next.map(|name| (shown.clone(), name)));
    }
    each_module(program, workers, |module| change_module(module, &names));
    for (module, function) in readers {
        let module = &mut program.modules[module];
        declare_calls(module, &function);
        module.functions.push(function);
    }
}

/// The types of the values of the promises that `modules` make.
fn made_in_all(modules: &[Module], workers: &dyn Workers) -> BTreeSet<Text> {
    let made = Mutex::new(BTreeSet::new());
    workers.each(modules.len(), &|at| {
        let own = made_in(&modules[at]);
        made.lock().expect("no thread stopped with the types").extend(own);
    });
    made.into_inner().expect("no thread stopped with the types")
}

/// The types of the values of the promises that a module makes.
fn made_in(module: &Module) -> Vec<Text> {
    let insts = module.functions.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts);
    let made = insts.filter_map(|inst| if let Op::PromiseNew { ty, .. } = &inst.op { Some(ty) } else { None });
    made.map(|ty| module.identity(ty)).collect()
}

/// The function `name` that reads a promise when it is one of `step`, and leaves the others to `next`.
fn reader(name: String, step: &Step<'_>, next: Option<String>) -> Function {
    let Conversion { function, signature, .. } = step.conversion;
    let (shown, span) = (&signature.ret, rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let mut body = Body::new(span);
    let promise = body.param(Type::promise(shown.clone()));
    let converted = body.block();
    for made in &step.made {
        let is_made = body.emit(Op::PromiseOf { promise, value: Some(made.clone()) }, Type::I1);
        let other = body.block();
        body.branch(is_made, converted, other);
        body.go_to(other);
    }
    let value = match next {
        Some(function) => Op::Call { function, args: vec![promise] },
        None => Op::Unary { op: UnaryOp::PromiseValue, arg: promise },
    };
    let value = body.emit(value, shown.clone());
    body.end(Op::Return(Some(value)));
    body.go_to(converted);
    let made = signature.params[0].clone();
    let promise = body.emit(Op::Convert { op: ConvertOp::Cast, ty: made.clone(), arg: promise }, made);
    let value = body.emit(Op::Call { function: function.clone(), args: vec![promise] }, shown.clone());
    body.end(Op::Return(Some(value)));
    let (params, locals, blocks) = body.finish(&[]).expect("a function without variables");
    Function { name, params, ret: shown.clone(), suspends: None, span, inlined: Vec::new(), locals, blocks }
}

/// Makes the reads of `module` calls of the functions `names`, by the value of the promise.
fn change_module(module: &mut Module, names: &BTreeMap<Text, String>) {
    let mut called: BTreeMap<String, Signature> = BTreeMap::new();
    let mut written = Vec::new();
    // The module keeps its functions meanwhile: the types of the calls come from them.
    for (at, function) in module.functions.iter().enumerate() {
        let reads = |op: &Op| matches!(op, Op::Unary { op: UnaryOp::PromiseValue, .. });
        if !function.blocks.iter().flat_map(|block| &block.insts).any(|inst| reads(&inst.op)) {
            continue;
        }
        let types = types_of(module, function);
        let mut function = function.clone();
        for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
            let Op::Unary { op: UnaryOp::PromiseValue, arg } = inst.op else { continue };
            let promise = &types[arg.0 as usize];
            let Type::Promise(value) = promise else { continue };
            let Some(name) = names.get(&module.identity(value)) else {
                // The value is as it was made.
                inst.unwind = None;
                continue;
            };
            called.insert(name.clone(), Signature::new(vec![promise.clone()], (**value).clone()));
            inst.op = Op::Call { function: name.clone(), args: vec![arg] };
        }
        written.push((at, function));
    }
    for (at, function) in written {
        module.functions[at] = function;
    }
    let own = format!("{}#", module.name);
    let others = called.into_iter().filter(|(name, _)| !name.starts_with(&own));
    module.declarations.extend(others.map(|(name, signature)| Declaration { name, signature }));
}
