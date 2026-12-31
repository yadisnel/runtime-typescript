//! The numbers of the top level that never change, such as `const DAY = 24 * 60 * 60`. Each core has its own copy of the
//! bindings of a module, so every read of one looks for the memory of the core; this pass puts the number in its place.
//!
//! A binding has the same number for the whole program when the program stores it once, in the code that starts the
//! modules, on every path of that code. What reads it earlier asks before whether it has its value, and still does.
//!
//! It runs after `inline.rs`, only for a release build: a change of the number would compile again each module that reads it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rtc_ir::inst::BinaryOp;
use rtc_ir::{Function, Initializers, Module, Op, Program, Type, Value};

/// A binding, by its name in the program, and what gives its number.
type Numbers = BTreeMap<String, Op>;

/// Replaces the reads of the bindings of `program` whose number is known.
pub fn run(program: &mut Program) {
    let starts = starts(program);
    // A boolean may be the one that says whether another binding has its value.
    let is_number = |ty: &Type| matches!(ty, Type::F64 | Type::F32 | Type::I32 | Type::I64);
    let once = stored_once(program, is_number);
    let mut known = Numbers::new();
    // A number may be of others: each turn knows those that the one before gave.
    loop {
        let found = found(program, &starts, &once, &known);
        if found.is_empty() {
            return;
        }
        for module in &mut program.modules {
            replace(module, &found);
        }
        known.extend(found);
    }
}

/// The functions that run once, when the program starts.
pub(crate) fn starts(program: &Program) -> BTreeSet<String> {
    let waiting = match &program.initializers {
        Initializers::Each(names) => return names.iter().cloned().collect(),
        Initializers::Waiting(name) => name,
    };
    let functions = program.modules.iter().flat_map(|module| &module.functions);
    let called = functions.filter(|function| function.name == *waiting).flat_map(ops).filter_map(|op| match op {
        Op::Call { function, .. } => Some(function.clone()),
        _ => None,
    });
    called.chain([waiting.clone()]).collect()
}

/// The bindings of a type that `is_asked` accepts and that the program stores in one place.
pub(crate) fn stored_once(program: &Program, is_asked: impl Fn(&Type) -> bool) -> BTreeSet<String> {
    let mut stores: BTreeMap<&str, usize> = BTreeMap::new();
    for module in &program.modules {
        for op in module.functions.iter().flat_map(ops) {
            if let Op::StoreGlobal { global, .. } = op {
                let global = &module.globals[*global as usize];
                if is_asked(&global.ty) {
                    *stores.entry(&global.name).or_default() += 1;
                }
            }
        }
    }
    stores.into_iter().filter(|(_, times)| *times == 1).map(|(name, _)| name.to_owned()).collect()
}

/// The numbers of the bindings `once` that are not `known`.
fn found(program: &Program, starts: &BTreeSet<String>, once: &BTreeSet<String>, known: &Numbers) -> Numbers {
    let mut out = Numbers::new();
    for module in &program.modules {
        for function in module.functions.iter().filter(|function| starts.contains(&function.name)) {
            let numbers = numbers(function);
            for (at, block) in function.blocks.iter().enumerate() {
                for inst in &block.insts {
                    let Op::StoreGlobal { global, value } = &inst.op else { continue };
                    let name = &module.globals[*global as usize].name;
                    let Some(number) = numbers.get(value) else { continue };
                    if once.contains(name) && !known.contains_key(name) && is_on_every_path(function, at) {
                        out.insert(name.clone(), number.clone());
                    }
                }
            }
        }
    }
    out
}

/// The constants of `function`, with those that its arithmetic makes of others.
fn numbers(function: &Function) -> HashMap<Value, Op> {
    let mut out: HashMap<Value, Op> = HashMap::new();
    // The blocks may not be in the order of the values. A number that is not seen for that is one that is read as before.
    for inst in function.blocks.iter().flat_map(|block| &block.insts) {
        let Some(result) = inst.result else { continue };
        let number = match &inst.op {
            op @ (Op::Iconst { .. } | Op::Fconst { .. }) => Some(op.clone()),
            Op::Binary { op, args } => arithmetic(*op, args.map(|arg| out.get(&arg).and_then(float))),
            _ => None,
        };
        out.extend(number.map(|number| (result, number)));
    }
    out
}

fn float(op: &Op) -> Option<f64> {
    match op {
        Op::Fconst { ty: Type::F64, bits } => Some(f64::from_bits(*bits)),
        _ => None,
    }
}

fn arithmetic(op: BinaryOp, args: [Option<f64>; 2]) -> Option<Op> {
    let [Some(a), Some(b)] = args else { return None };
    let number = match op {
        BinaryOp::Fadd => a + b,
        BinaryOp::Fsub => a - b,
        BinaryOp::Fmul => a * b,
        BinaryOp::Fdiv => a / b,
        _ => return None,
    };
    Some(Op::Fconst { ty: Type::F64, bits: number.to_bits() })
}

/// Whether `function` does not return without the block `at`.
pub(crate) fn is_on_every_path(function: &Function, at: usize) -> bool {
    let mut seen = vec![false; function.blocks.len()];
    let mut pending = vec![0];
    while let Some(block) = pending.pop() {
        if block == at || std::mem::replace(&mut seen[block], true) {
            continue;
        }
        for inst in &function.blocks[block].insts {
            if matches!(inst.op, Op::Return(_)) {
                return false;
            }
            pending.extend(inst.op.edges().into_iter().chain(&inst.unwind).map(|edge| edge.block.0 as usize));
        }
    }
    true
}

fn replace(module: &mut Module, found: &Numbers) {
    let numbers: Vec<Option<&Op>> = module.globals.iter().map(|global| found.get(&global.name)).collect();
    for inst in module.functions.iter_mut().flat_map(|function| &mut function.blocks).flat_map(|block| &mut block.insts)
    {
        if let Op::LoadGlobal(global) = inst.op
            && let Some(number) = numbers[global as usize]
        {
            inst.op = number.clone();
        }
    }
}

fn ops(function: &Function) -> impl Iterator<Item = &Op> {
    function.blocks.iter().flat_map(|block| &block.insts).map(|inst| &inst.op)
}
