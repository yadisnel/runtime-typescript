//! Promises shown as others (009 FR-005): a `Promise<A>` goes where a `Promise<A | B>` is asked for and is still the same
//! object, so its value stays as it was made. A read of a type of promise that others are shown as becomes a call of a
//! function that looks at the header and converts the value.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rtc_ir::inst::{ConvertOp, UnaryOp};
use rtc_ir::{Declaration, Function, Module, Op, Program, Signature, Type};

use crate::async_sm::types_of;
use crate::body::Body;

/// What the names of the functions that convert a value have after that of their module. Each takes the promise and
/// gives its value as one of the other promise.
pub(crate) const CONVERTS: &str = "#@settled.";

/// The texts of types of values: those of a promise and of the promises it is shown as.
type Text = String;

/// A function that converts values.
struct Conversion {
    module: usize,
    function: String,
    signature: Signature,
}

/// A step of the read of a promise: the promises made with one of `made` go through a conversion.
struct Step<'c> {
    made: Vec<Text>,
    conversion: &'c Conversion,
}

/// Changes the reads of `program`.
pub(crate) fn change(program: &mut Program) {
    let conversions = conversions(program);
    if conversions.is_empty() {
        return;
    }
    let made: BTreeSet<Text> = program.modules.iter().flat_map(made_in).collect();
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
    for module in &mut program.modules {
        change_module(module, &names);
    }
    for (module, function) in readers {
        let module = &mut program.modules[module];
        declare_calls(module, &function);
        module.functions.push(function);
    }
}

/// The conversions of the program, by the value of the promise shown and that of the promise made.
fn conversions(program: &Program) -> BTreeMap<Text, BTreeMap<Text, Conversion>> {
    let mut out: BTreeMap<Text, BTreeMap<Text, Conversion>> = BTreeMap::new();
    for (at, module) in program.modules.iter().enumerate() {
        for function in module.functions.iter().filter(|function| function.name.contains(CONVERTS)) {
            let signature = function.signature();
            let [Type::Promise(made)] = signature.params.as_slice() else { continue };
            let (shown, made) = (module.identity(&signature.ret), module.identity(made));
            let conversion = Conversion { module: at, function: function.name.clone(), signature };
            // Two modules that have the same conversion have the same code.
            out.entry(shown).or_default().entry(made).or_insert(conversion);
        }
    }
    out
}

/// The types of the values of the promises that a module makes.
fn made_in(module: &Module) -> Vec<Text> {
    let insts = module.functions.iter().flat_map(|function| &function.blocks).flat_map(|block| &block.insts);
    let made = insts.filter_map(|inst| if let Op::PromiseNew { ty, .. } = &inst.op { Some(ty) } else { None });
    made.map(|ty| module.identity(ty)).collect()
}

/// The steps of the read of a promise shown with the value `shown`. A promise may have been shown as others before: each
/// one goes through the conversions of the shortest way.
fn steps<'c>(
    shown: &str,
    conversions: &'c BTreeMap<Text, BTreeMap<Text, Conversion>>,
    made: &BTreeSet<Text>,
) -> Vec<Step<'c>> {
    let direct = conversions.get(shown).into_iter().flatten().filter(|(from, _)| *from != shown);
    let mut last: BTreeMap<&str, &str> = direct.clone().map(|(from, _)| (from.as_str(), from.as_str())).collect();
    let mut pending: VecDeque<&str> = last.keys().copied().collect();
    while let Some(text) = pending.pop_front() {
        for from in conversions.get(text).into_iter().flat_map(BTreeMap::keys) {
            if from != shown && !last.contains_key(from.as_str()) {
                last.insert(from, last[text]);
                pending.push_back(from);
            }
        }
    }
    let steps = direct.map(|(from, conversion)| {
        let through = last.iter().filter(|(text, by)| **by == from.as_str() && made.contains(**text));
        Step { made: through.map(|(text, _)| (*text).to_owned()).collect(), conversion }
    });
    steps.filter(|step| !step.made.is_empty()).collect()
}

/// The function `name` that reads a promise when it is one of `step`, and leaves the others to `next`.
fn reader(name: String, step: &Step<'_>, next: Option<String>) -> Function {
    let Conversion { function, signature, .. } = step.conversion;
    let (shown, span) = (&signature.ret, rtc_ir::Span { file: 0, line: 1, column: 1, call: 0 });
    let mut body = Body::new(span);
    let promise = body.param(Type::promise(shown.clone()));
    let converted = body.block();
    for made in &step.made {
        let is_made = body.emit(Op::PromiseOf { promise, value: made.clone() }, Type::I1);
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
    let mut functions = std::mem::take(&mut module.functions);
    let mut called: BTreeMap<String, Signature> = BTreeMap::new();
    for function in &mut functions {
        let reads = |op: &Op| matches!(op, Op::Unary { op: UnaryOp::PromiseValue, .. });
        if !function.blocks.iter().flat_map(|block| &block.insts).any(|inst| reads(&inst.op)) {
            continue;
        }
        let types = types_of(module, function);
        for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
            let Op::Unary { op: UnaryOp::PromiseValue, arg } = inst.op else { continue };
            let promise = &types[arg.0 as usize];
            let Type::Promise(value) = promise else { continue };
            let Some(name) = names.get(&module.identity(value)) else { continue };
            called.insert(name.clone(), Signature { params: vec![promise.clone()], ret: (**value).clone() });
            inst.op = Op::Call { function: name.clone(), args: vec![arg] };
        }
    }
    module.functions = functions;
    let own = format!("{}#", module.name);
    let others = called.into_iter().filter(|(name, _)| !name.starts_with(&own));
    module.declarations.extend(others.map(|(name, signature)| Declaration { name, signature }));
}

/// Declares in `module` the reader of another module that `function`, a reader, leaves promises to.
fn declare_calls(module: &mut Module, function: &Function) {
    let own = format!("{}#", module.name);
    let calls = function.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| match &inst.op {
        Op::Call { function, .. } if !function.starts_with(&own) => Some(function.clone()),
        _ => None,
    });
    let new: Vec<String> = calls.filter(|name| module.declarations.iter().all(|known| known.name != *name)).collect();
    let signature = function.signature();
    let new = new.into_iter().map(|name| Declaration { name, signature: signature.clone() });
    module.declarations.extend(new);
}
