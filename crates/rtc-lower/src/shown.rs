//! What promises, arrays and tuples shown as others have in common: the conversions of the program, and the way that
//! each type a value was made with takes through them.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rtc_ir::{Declaration, Function, Module, Op, Program, Signature, Type};

use crate::body::Body;

/// The texts of types of values: those of a promise or of an array, or a tuple, and of those it is shown as.
pub(crate) type Text = String;

/// A function that converts values.
pub(crate) struct Conversion {
    pub module: usize,
    pub function: String,
    pub signature: Signature,
}

/// A step of a read: what was made with one of the types `made` goes through a conversion.
pub(crate) struct Step<'c> {
    pub made: Vec<Text>,
    pub conversion: &'c Conversion,
}

/// The conversions of the program, by the type of the value as it is shown and as it was made: the functions with
/// `mark` in their names, which take what holds it and give it.
pub(crate) fn conversions(program: &Program, mark: &str) -> BTreeMap<Text, BTreeMap<Text, Conversion>> {
    let mut out: BTreeMap<Text, BTreeMap<Text, Conversion>> = BTreeMap::new();
    for (at, module) in program.modules.iter().enumerate() {
        for function in module.functions.iter().filter(|function| function.name.contains(mark)) {
            let signature = function.signature();
            let made = match signature.params.first() {
                Some(Type::Promise(made) | Type::Array(made)) => &**made,
                Some(tuple @ Type::Struct(_)) => tuple,
                _ => continue,
            };
            let (shown, made) = (module.identity(&signature.ret), module.identity(made));
            let conversion = Conversion { module: at, function: function.name.clone(), signature };
            // Two modules that have the same conversion have the same code.
            out.entry(shown).or_default().entry(made).or_insert(conversion);
        }
    }
    out
}

/// The steps of the read of what is shown with the value `shown`. It may have been shown as others before: each one goes
/// through the conversions of the shortest way.
pub(crate) fn steps<'c>(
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

/// Declares in `module` the reader of another module that `function`, a reader, leaves the others to.
pub(crate) fn declare_calls(module: &mut Module, function: &Function) {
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

/// Ends `body` with what `op` gives, a `ret`.
pub(crate) fn finish(body: &mut Body, op: Op, ret: &Type) {
    let value = if *ret == Type::Void {
        body.effect(op);
        None
    } else {
        Some(body.emit(op, ret.clone()))
    };
    body.end(Op::Return(value));
}

/// The function `name` with the code `body`.
pub(crate) fn ended(body: Body, name: String, ret: Type) -> Function {
    let span = body.span;
    let (params, locals, blocks) = body.finish(&[]).expect("a function without variables");
    Function { name, params, ret, suspends: None, span, inlined: Vec::new(), locals, blocks }
}
