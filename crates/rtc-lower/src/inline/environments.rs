//! The objects that only their own function reads once its calls are inlined, as the environment of a closure whose code
//! runs where it is made and a literal given to an inlined function: the reads of a field take what was stored in it,
//! and then the object and the closure go. In a development build an object that a variable of the program names stays,
//! for the debugger (017 FR-002).

use std::collections::{HashMap, HashSet};

use rtc_ir::inst::ConvertOp;
use rtc_ir::{Function, Inst, Local, Op, Type, Value};

use super::insts;
use super::splice::replace;

/// The value of each field of some objects.
type Own = HashMap<Value, HashMap<u32, Value>>;

/// Removes from `function` the closures that nothing uses and the objects that only its own code reads, except those that
/// a variable of the program names when `keeps_named`. Of these only the reads of closures go, whose code is inlined.
pub(super) fn forward(function: &mut Function, keeps_named: bool) {
    loop {
        let used: HashSet<Value> = insts(function).flat_map(Inst::uses).collect();
        let before = insts(function).count();
        remove(function, |inst| {
            let of_closure = matches!(inst.op, Op::MakeClosure { .. }) || cast_of_closure(inst).is_some();
            of_closure && inst.result.is_some_and(|value| !used.contains(&value))
        });
        let names = names_of_objects(function);
        let own = own_objects(function, &names);
        let kept = if keeps_named { named_objects(function, &names) } else { HashSet::new() };
        let goes =
            |value: &Value| names.get(value).is_some_and(|object| own.contains_key(object) && !kept.contains(object));
        let closures: HashSet<Value> = insts(function)
            .filter(|inst| matches!(inst.op, Op::MakeClosure { .. }) || cast_of_closure(inst).is_some())
            .filter_map(|inst| inst.result)
            .collect();
        let mut reads = HashMap::new();
        for inst in insts(function) {
            if let Op::LoadField { object, field } = &inst.op
                && let Some(value) = names.get(object).and_then(|object| own.get(object)?.get(field))
                && (goes(object) || closures.contains(value))
            {
                reads.extend(inst.result.map(|result| (result, *value)));
            }
        }
        remove(function, |inst| match &inst.op {
            Op::Alloc { .. } | Op::Convert { .. } => inst.result.as_ref().is_some_and(goes),
            Op::LoadField { .. } => inst.result.is_some_and(|result| reads.contains_key(&result)),
            Op::StoreField { object, .. } => goes(object),
            _ => false,
        });
        let locals = std::mem::take(&mut function.locals).into_iter();
        function.locals = locals
            .filter_map(|local| if goes(&local.value) { moved(local, &names, &own) } else { Some(local) })
            .collect();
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

/// The objects of `names` that a variable of the program is. Those of the library are not for its user.
fn named_objects(function: &Function, names: &HashMap<Value, Value>) -> HashSet<Value> {
    let of_program = |local: &&Local| {
        let around = (local.call as usize).checked_sub(1).map(|call| &function.inlined[call].function);
        local.path.is_empty() && !around.unwrap_or(&function.name).starts_with("rt:")
    };
    function.locals.iter().filter(of_program).filter_map(|local| names.get(&local.value).copied()).collect()
}

/// The variable `local` without the object that led to it.
fn moved(local: Local, names: &HashMap<Value, Value>, own: &Own) -> Option<Local> {
    let Some(fields) = names.get(&local.value).and_then(|object| own.get(object)) else { return Some(local) };
    let (field, path) = local.path.split_first()?;
    Some(Local { value: *fields.get(field)?, path: path.to_vec(), ..local })
}

fn remove(function: &mut Function, goes: impl Fn(&Inst) -> bool) {
    for block in &mut function.blocks {
        block.insts.retain(|inst| !goes(inst));
    }
}

/// The objects with a shape that `function` makes, by each of their names: the one of the allocation, and those that a
/// cast to a pointer, or from it to the same shape, gives them.
fn names_of_objects(function: &Function) -> HashMap<Value, Value> {
    let mut shapes: HashMap<Value, u32> = HashMap::new();
    let mut names: HashMap<Value, Value> = HashMap::new();
    let mut casts: Vec<(Value, Value, Option<u32>)> = Vec::new();
    for inst in insts(function) {
        let Some(result) = inst.result else { continue };
        match &inst.op {
            Op::Alloc { ty: Type::Struct(shape), .. } => {
                shapes.insert(result, *shape);
                names.insert(result, result);
            }
            Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg } => casts.push((result, *arg, None)),
            Op::Convert { op: ConvertOp::Cast, ty: Type::Struct(shape), arg } => {
                casts.push((result, *arg, Some(*shape)));
            }
            _ => {}
        }
    }
    // A cast may be written before the one it reads, in a block that runs later.
    let mut known = 0;
    while known != names.len() {
        known = names.len();
        for (result, from, shape) in &casts {
            let object = names.get(from).copied();
            if let Some(object) = object.filter(|object| shape.is_none_or(|shape| shapes[object] == shape)) {
                names.insert(*result, object);
            }
        }
    }
    names
}

/// The objects that only their stores and the reads of their fields use, by any of their `names`. Each field has its
/// value before the object is read: the stores are in the block that makes it, before its first read.
fn own_objects(function: &Function, names: &HashMap<Value, Value>) -> Own {
    let mut out: Own = HashMap::new();
    let mut stores: HashMap<Value, usize> = HashMap::new();
    let mut others: HashSet<Value> = HashSet::new();
    for block in &function.blocks {
        let mut made: HashSet<Value> = HashSet::new();
        for inst in &block.insts {
            match &inst.op {
                Op::Alloc { ty: Type::Struct(_), .. } => {
                    if let Some(object) = inst.result {
                        made.insert(object);
                        out.insert(object, HashMap::new());
                    }
                }
                Op::StoreField { object, field, value, .. } => {
                    others.extend(names.get(value));
                    let Some(object) = names.get(object) else { continue };
                    *stores.entry(*object).or_default() += 1;
                    if let Some(fields) = out.get_mut(object).filter(|_| made.contains(object)) {
                        fields.insert(*field, *value);
                    }
                }
                Op::LoadField { object, .. } => {
                    made.retain(|object_made| names.get(object) != Some(object_made));
                }
                Op::Convert { .. } if inst.result.is_some_and(|result| names.contains_key(&result)) => {}
                _ => others.extend(inst.uses().iter().filter_map(|value| names.get(value))),
            }
        }
    }
    for inst in insts(function) {
        if let Op::LoadField { object, field } = &inst.op
            && let Some(object) = names.get(object)
            && out.get(object).is_some_and(|fields| !fields.contains_key(field))
        {
            others.insert(*object);
        }
    }
    out.retain(|object, fields| !others.contains(object) && stores.get(object).is_none_or(|n| *n == fields.len()));
    out
}
