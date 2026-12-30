//! The objects of the frame that inlined code stores in another object. The analysis keeps an object in the frame when the
//! function it is given to lets nothing keep it after the call. With the code of both in one function, the object is a
//! value stored in it, which the IR does not allow for the frame, so it goes to the arena.

use std::collections::HashSet;

use rtc_ir::inst::Region;
use rtc_ir::{Function, Module, Op, Type, Value};

use super::insts;
use crate::alloc::aliases;

/// Moves to the arena the objects of the frame that `function`, a function of `module`, stores.
pub(super) fn settle(module: &Module, function: &mut Function) {
    let stored: HashSet<Value> = insts(function)
        .filter_map(|inst| match &inst.op {
            Op::StoreField { value, .. }
            | Op::StoreElem { value, .. }
            | Op::ArrayPush { value, .. }
            | Op::StoreGlobal { value, .. }
            | Op::Return(Some(value))
            | Op::Throw(value)
            | Op::PromiseResolve { value: Some(value), .. }
            | Op::PromiseReject { error: value, .. } => Some(*value),
            _ => None,
        })
        .collect();
    let made: Vec<(Value, Type)> = insts(function)
        .filter_map(|inst| match &inst.op {
            Op::Alloc { region: Region::Stack, ty, .. } => Some((inst.result?, ty.clone())),
            _ => None,
        })
        .collect();
    for (object, ty) in made {
        let names = aliases(function, object);
        if names.is_disjoint(&stored) {
            continue;
        }
        for inst in function.blocks.iter_mut().flat_map(|block| &mut block.insts) {
            match &mut inst.op {
                Op::Alloc { region, .. } if inst.result == Some(object) => *region = Region::Arena,
                // The heap takes the object when there is no arena.
                Op::StoreField { object: target, field, barrier, .. } if names.contains(target) => {
                    let Type::Struct(shape) = ty else { continue };
                    *barrier |= module.is_collected(&module.shapes[shape as usize].fields[*field as usize].ty);
                }
                Op::StoreElem { array, barrier, .. } | Op::ArrayPush { array, barrier, .. }
                    if names.contains(array) =>
                {
                    let Type::Array(element) = &ty else { continue };
                    *barrier |= module.is_collected(element);
                }
                _ => {}
            }
        }
    }
}
