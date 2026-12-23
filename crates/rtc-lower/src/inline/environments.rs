//! The environments of the closures whose code runs where they are made: the reads of a field take what was stored in
//! it, and then the environment and the closure go.

use std::collections::{HashMap, HashSet};

use rtc_ir::inst::ConvertOp;
use rtc_ir::{Function, Inst, Local, Module, Op, Type, Value};

use super::insts;
use super::splice::replace;

/// The end of the name of the shape of an environment.
const ENVIRONMENT: &str = "@env";

/// Removes from `function` the closures that nothing uses and the environments that only its own code reads.
pub(super) fn forward(module: &Module, function: &mut Function) {
    loop {
        let used: HashSet<Value> = insts(function).flat_map(Inst::uses).collect();
        let before = insts(function).count();
        remove(function, |inst| {
            let of_closure = matches!(inst.op, Op::MakeClosure { .. }) || cast_of_closure(inst).is_some();
            of_closure && inst.result.is_some_and(|value| !used.contains(&value))
        });
        let own = environments(module, function);
        let mut reads = HashMap::new();
        for inst in insts(function) {
            if let Op::LoadField { object, field } = &inst.op
                && let Some(value) = own.get(object).and_then(|fields| fields.get(field))
            {
                reads.extend(inst.result.map(|result| (result, *value)));
            }
        }
        remove(function, |inst| match &inst.op {
            Op::Alloc { .. } => inst.result.is_some_and(|value| own.contains_key(&value)),
            Op::LoadField { object, .. } | Op::StoreField { object, .. } => own.contains_key(object),
            _ => false,
        });
        function.locals = std::mem::take(&mut function.locals).into_iter().filter_map(|l| moved(l, &own)).collect();
        replace(function, &reads);
        if insts(function).count() == before {
            return;
        }
    }
}

/// The closure that `inst` gives another signature, as an adapter keeps the one it calls.
pub(super) fn cast_of_closure(inst: &Inst) -> Option<Value> {
    match &inst.op {
        Op::Convert { op: ConvertOp::Cast, ty: Type::Closure(_), arg } => Some(*arg),
        _ => None,
    }
}

/// The variable `local` without the environment that led to it.
fn moved(local: Local, own: &HashMap<Value, HashMap<u32, Value>>) -> Option<Local> {
    let Some(fields) = own.get(&local.value) else { return Some(local) };
    let (field, path) = local.path.split_first()?;
    Some(Local { value: *fields.get(field)?, path: path.to_vec(), ..local })
}

fn remove(function: &mut Function, goes: impl Fn(&Inst) -> bool) {
    for block in &mut function.blocks {
        block.insts.retain(|inst| !goes(inst));
    }
}

/// The environments that only their stores and the reads of their fields use, with the value of each field. Each field
/// has its value before the environment is read.
fn environments(module: &Module, function: &Function) -> HashMap<Value, HashMap<u32, Value>> {
    let is_environment =
        |ty: &Type| matches!(ty, Type::Struct(shape) if module.shapes[*shape as usize].name.ends_with(ENVIRONMENT));
    let mut out: HashMap<Value, HashMap<u32, Value>> = HashMap::new();
    for block in &function.blocks {
        for (position, inst) in block.insts.iter().enumerate() {
            if let (Op::Alloc { ty, .. }, Some(object)) = (&inst.op, inst.result)
                && is_environment(ty)
            {
                let stores = block.insts[position + 1..].iter().map_while(|inst| match &inst.op {
                    Op::StoreField { object: target, field, value, .. } if *target == object => Some((*field, *value)),
                    _ => None,
                });
                out.insert(object, stores.collect());
            }
        }
    }
    let mut stores: HashMap<Value, usize> = HashMap::new();
    let mut others: HashSet<Value> = HashSet::new();
    for inst in insts(function) {
        match &inst.op {
            Op::StoreField { object, value, .. } => {
                *stores.entry(*object).or_default() += 1;
                others.insert(*value);
            }
            Op::LoadField { object, field } if out.get(object).is_none_or(|fields| fields.contains_key(field)) => {}
            _ => others.extend(inst.uses()),
        }
    }
    out.retain(|object, fields| !others.contains(object) && stores.get(object).is_none_or(|n| *n == fields.len()));
    out
}
