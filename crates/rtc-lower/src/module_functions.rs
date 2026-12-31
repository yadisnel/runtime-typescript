//! The functions that a binding of the top level always holds, as in `const area = (side: number) => side * side` or
//! `i32.tryParse = …`. The code calls them through the closure in the binding, of which each core has its own; this pass
//! calls the function by its name.
//!
//! A binding holds the same function for the whole program when the program stores it once, in the code that starts the
//! modules, on every path of that code, and the function captures nothing. What reads it earlier asks before whether it has
//! its value, and still does.
//!
//! It runs before `inline.rs`, which can then take the code of the small ones, and only for a release build: a binding that
//! gets another function would compile again each module that calls it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_ir::inst::ConvertOp;
use rtc_ir::{Function, Inst, Module, Op, Program, Type, Value, import};

use crate::inline::{Marks, values_of};
use crate::module_numbers::{is_on_every_path, starts, stored_once};

/// A function that a binding holds.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    function: String,
    /// The module that has it.
    module: usize,
}

/// Calls by its name each function of `program` that a binding always holds, and notes in `marks` which of those calls are
/// inlined.
pub fn run(program: &mut Program, marks: &mut Marks) {
    let bindings = bindings(program);
    if bindings.is_empty() {
        return;
    }
    for at in 0..program.modules.len() {
        let mut module = std::mem::take(&mut program.modules[at]);
        for held in call_by_name(&mut module, &bindings, marks) {
            if held.module != at {
                import::declaration(&program.modules[held.module], &mut module, &held.function);
            }
        }
        program.modules[at] = module;
    }
}

/// The bindings of `program` that always hold one function, by their names.
fn bindings(program: &Program) -> BTreeMap<String, Held> {
    let once = stored_once(program, |ty| matches!(ty, Type::Closure(_)));
    let starts = starts(program);
    let mut out = BTreeMap::new();
    for (at, module) in program.modules.iter().enumerate() {
        for function in module.functions.iter().filter(|function| starts.contains(&function.name)) {
            let made: HashMap<Value, &String> = insts(function)
                .filter_map(|inst| match &inst.op {
                    Op::MakeClosure { function, env: None } => Some((inst.result?, function)),
                    _ => None,
                })
                .collect();
            for (block, data) in function.blocks.iter().enumerate() {
                for inst in &data.insts {
                    let Op::StoreGlobal { global, value } = &inst.op else { continue };
                    let name = &module.globals[*global as usize].name;
                    let Some(held) = made.get(value).filter(|_| once.contains(name)) else { continue };
                    if is_on_every_path(function, block) {
                        out.insert(name.clone(), Held { function: (*held).clone(), module: at });
                    }
                }
            }
        }
    }
    out
}

/// Changes the calls of what `bindings` hold in the functions of `module`. Gives the functions that it calls now.
fn call_by_name<'b>(module: &mut Module, bindings: &'b BTreeMap<String, Held>, marks: &mut Marks) -> Vec<&'b Held> {
    let globals: Vec<Option<&Held>> = module.globals.iter().map(|global| bindings.get(&global.name)).collect();
    let mut called: BTreeMap<&str, &Held> = BTreeMap::new();
    for function in &mut module.functions {
        let loads: HashMap<Value, &Held> = insts(function)
            .filter_map(|inst| match inst.op {
                Op::LoadGlobal(global) => Some((inst.result?, globals[global as usize]?)),
                _ => None,
            })
            .collect();
        for held in rewrite(function, &loads, |inst, held| marks.name_call(&module.name, inst.span, &held.function)) {
            called.insert(&held.function, held);
        }
    }
    called.into_values().collect()
}

/// Calls by its name each closure of `loads` that `function` calls, after telling `note`. Gives those it calls.
fn rewrite<'b>(
    function: &mut Function,
    loads: &HashMap<Value, &'b Held>,
    mut note: impl FnMut(&Inst, &Held),
) -> Vec<&'b Held> {
    let mut called = Vec::new();
    if loads.is_empty() {
        return called;
    }
    let mut next = values_of(function);
    for block in &mut function.blocks {
        let mut insts = Vec::with_capacity(block.insts.len());
        for mut inst in std::mem::take(&mut block.insts) {
            if let Op::CallIndirect { closure, args } = &mut inst.op
                && let Some(held) = loads.get(closure).copied()
            {
                let (null, env) = (Value(next), Value(next + 1));
                next += 2;
                let args = [env].into_iter().chain(args.drain(..)).collect();
                insts.push(Inst { result: Some(null), op: Op::Null, unwind: None, span: inst.span });
                let cast = Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: null };
                insts.push(Inst { result: Some(env), op: cast, unwind: None, span: inst.span });
                inst.op = Op::Call { function: held.function.clone(), args };
                note(&inst, held);
                called.push(held);
            }
            insts.push(inst);
        }
        block.insts = insts;
    }
    if !called.is_empty() {
        remove_unread(function, loads);
    }
    called
}

/// Removes the reads `loads` whose value nothing uses now.
fn remove_unread(function: &mut Function, loads: &HashMap<Value, &Held>) {
    let used: HashSet<Value> = insts(function).flat_map(Inst::uses).collect();
    let named: BTreeSet<Value> = function.locals.iter().map(|local| local.value).collect();
    let is_unread = |value: Value| loads.contains_key(&value) && !used.contains(&value) && !named.contains(&value);
    for block in &mut function.blocks {
        block.insts.retain(|inst| !inst.result.is_some_and(is_unread));
    }
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}
