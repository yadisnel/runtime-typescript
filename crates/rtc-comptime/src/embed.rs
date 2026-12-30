//! The results of the calls of `comptime` in the program: each one takes the place of the code that
//! gave it, and the functions that nothing else needs go.

use std::collections::{BTreeSet, HashMap, HashSet};

use rtc_ir::text::Wtf8;
use rtc_ir::{Function, Inst, Module, Op, Program, Value, import};

use crate::trim::{named, ops};

/// The text that a module of a worker gives; nothing when it gives none.
#[must_use]
pub fn text(result: &Module) -> Option<String> {
    result.functions.iter().flat_map(ops).find_map(|op| match op {
        Op::Strconst(text) => Some(written(text)),
        _ => None,
    })
}

/// The characters of `text`. Half of a pair of surrogates is in no text of a file.
fn written(text: &Wtf8) -> String {
    let points = text.code_points().into_iter();
    points.map(|point| char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// The result that a module of a worker gives, changed by `read`; the module as it is when it gives no text.
///
/// # Errors
///
/// The one of `read`.
pub fn read_text<E>(result: &mut Module, read: impl FnOnce(&str) -> Result<String, E>) -> Result<(), E> {
    let blocks = result.functions.iter_mut().flat_map(|function| &mut function.blocks);
    let mut texts = blocks.flat_map(|block| &mut block.insts).filter_map(|inst| match &mut inst.op {
        Op::Strconst(text) => Some(text),
        _ => None,
    });
    let Some(text) = texts.next() else { return Ok(()) };
    *text = read(&written(text))?.as_str().into();
    Ok(())
}

/// Puts `results` in the place of the functions of their names and of the calls of these.
pub fn place(program: &mut Program, results: &[Module]) {
    for result in results {
        let Some(function) = result.functions.first() else { continue };
        let home = program.modules.iter_mut().find(|m| m.functions.iter().any(|f| f.name == function.name));
        if let Some(home) = home {
            place_one(home, result, function);
        }
    }
}

/// Puts the code of `function`, of the module `result`, in the place of the function of its name and of its calls.
fn place_one(home: &mut Module, result: &Module, function: &Function) {
    let code = import::function(result, home, function.clone());
    for caller in &mut home.functions {
        if caller.name == code.name {
            caller.blocks.clone_from(&code.blocks);
            caller.locals.clear();
            caller.inlined.clear();
            continue;
        }
        let mut next = next_value(caller);
        for block in &mut caller.blocks {
            while let Some(at) = block.insts.iter().position(|inst| calls(inst, &code.name)) {
                let call = block.insts[at].clone();
                block.insts.splice(at..=at, instead(&call, &code, &mut next));
            }
        }
    }
}

fn calls(inst: &Inst, name: &str) -> bool {
    matches!(&inst.op, Op::Call { function, .. } if function == name)
}

/// The first number that no value of `function` has.
fn next_value(function: &Function) -> u32 {
    let params = function.params.iter().chain(function.blocks.iter().flat_map(|block| &block.params));
    let insts = function.blocks.iter().flat_map(|block| &block.insts);
    let values = params.map(|param| param.value).chain(insts.filter_map(|inst| inst.result));
    values.map(|value| value.0 + 1).max().unwrap_or(0)
}

/// The instructions of `code`, which gives a value, in the place of `call`.
fn instead(call: &Inst, code: &Function, next: &mut u32) -> Vec<Inst> {
    let Some((Inst { op: Op::Return(Some(given)), .. }, insts)) =
        code.blocks.first().and_then(|block| block.insts.split_last())
    else {
        return Vec::new();
    };
    let mut values: HashMap<Value, Value> = HashMap::new();
    for inst in insts {
        let result = inst.result.unwrap_or(*given);
        let value = if result == *given { call.result.unwrap_or(Value(*next)) } else { Value(*next) };
        *next += 1;
        values.insert(result, value);
    }
    let renamed = |value: Value| values.get(&value).copied().unwrap_or(value);
    let moved = insts.iter().map(|inst| {
        let mut inst = Inst { result: inst.result.map(renamed), span: call.span, ..inst.clone() };
        inst.map_uses(&renamed);
        // The copy of a constant can find no memory, which the `try` around the call catches.
        inst.unwind = call.unwind.clone().filter(|_| matches!(inst.op, Op::CallRuntime { .. }));
        inst
    });
    moved.collect()
}

/// Removes the functions of `removable` that nothing else names, but not those that code outside the program calls,
/// `kept`.
pub fn remove(program: &mut Program, removable: &BTreeSet<String>, kept: &BTreeSet<String>) {
    let functions = || program.modules.iter().flat_map(|module| &module.functions);
    let by_name: HashMap<&str, &Function> = functions().map(|function| (&*function.name, function)).collect();
    let is_out = |name: &str| removable.contains(name) && !kept.contains(name);
    let slots = program.modules.iter().flat_map(|module| &module.vtables).flat_map(|vtable| &vtable.slots);
    let in_vtables = slots.filter_map(|slot| slot.function.as_deref());
    let mut pending: Vec<&str> = by_name.keys().copied().filter(|name| !is_out(name)).chain(in_vtables).collect();
    let mut alive: HashSet<&str> = HashSet::new();
    while let Some(name) = pending.pop() {
        if alive.insert(name) {
            pending.extend(by_name.get(name).into_iter().flat_map(|function| ops(function)).filter_map(named));
        }
    }
    let gone: HashSet<String> =
        by_name.keys().filter(|name| !alive.contains(**name)).map(|name| (*name).to_owned()).collect();
    for module in &mut program.modules {
        module.functions.retain(|function| !gone.contains(&function.name));
        module.declarations.retain(|declaration| !gone.contains(&declaration.name));
    }
}
