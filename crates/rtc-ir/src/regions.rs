//! The rules of regions (009 FR-003, FR-014): an object of the frame does not leave the function, and a store that
//! could put a pointer to an arena in the heap runs the barrier that checks it (008 FR-006).

use std::collections::HashSet;

use crate::func::Function;
use crate::inst::{ConvertOp, Inst, Op, Region, Value};

/// What a function knows of the regions of its values.
#[derive(Debug)]
pub struct Regions {
    /// The values that may point to an object of `alloc_stack`.
    stack: HashSet<Value>,
    /// The values that surely point to an object of `alloc_stack`, `alloc_arena` or `alloc_place` of this function.
    local: HashSet<Value>,
    /// The places of the frame that the function gives to others.
    spaces: HashSet<Value>,
}

impl Regions {
    /// The regions of `function`, whose edges all go to blocks it has.
    #[must_use]
    pub fn new(function: &Function) -> Self {
        let mut out = Self { stack: HashSet::new(), local: HashSet::new(), spaces: HashSet::new() };
        while out.visit(function) {}
        out
    }

    /// One walk over the function; whether it learnt something.
    fn visit(&mut self, function: &Function) -> bool {
        let known = |of: &Self| of.stack.len() + of.local.len() + of.spaces.len();
        let before = known(self);
        for inst in function.blocks.iter().flat_map(|b| &b.insts) {
            if let Some(result) = inst.result {
                self.define(result, &inst.op);
            }
            for edge in inst.all_edges() {
                // The parameters the edge itself fills come first, and an object of the frame is never one.
                let params = &function.blocks[edge.block.0 as usize].params;
                for (param, arg) in params.iter().rev().zip(edge.args.iter().rev()) {
                    if self.stack.contains(arg) {
                        self.stack.insert(param.value);
                    }
                }
            }
        }
        known(self) > before
    }

    fn define(&mut self, result: Value, op: &Op) {
        match op {
            Op::Alloc { region: Region::Stack, .. } => {
                self.stack.insert(result);
                self.local.insert(result);
            }
            Op::Alloc { region: Region::Arena | Region::Place, .. } => {
                self.local.insert(result);
            }
            Op::FrameSpace(_) => {
                self.spaces.insert(result);
            }
            // The object that the call gives may be in the place it takes.
            Op::Call { args, .. } if args.iter().any(|arg| self.spaces.contains(arg)) => {
                self.stack.insert(result);
            }
            Op::Convert { op: ConvertOp::Cast, arg, .. } | Op::CheckedCast { value: arg, .. } => {
                if self.local.contains(arg) {
                    self.local.insert(result);
                }
                self.follow(*arg, result);
            }
            Op::MakeUnion { value, .. } | Op::UnionPayload { value, .. } | Op::MakeClosure { env: Some(value), .. } => {
                self.follow(*value, result);
            }
            Op::BindClosure { closure, object } => {
                self.follow(*closure, result);
                self.follow(*object, result);
            }
            _ => {}
        }
    }

    fn follow(&mut self, from: Value, to: Value) {
        if self.stack.contains(&from) {
            self.stack.insert(to);
        }
    }

    /// Whether `target`, which something is stored into, may be in the heap: this function did not surely make it in its
    /// frame or in the arena.
    #[must_use]
    pub fn may_be_in_heap(&self, target: Value) -> bool {
        !self.local.contains(&target)
    }

    /// Checks `inst`; `is_collected` tells whether a value holds pointers the collector follows.
    ///
    /// # Errors
    ///
    /// The rule it breaks.
    pub fn check(&self, inst: &Inst, is_collected: impl Fn(Value) -> bool) -> Result<(), String> {
        let (target, value, barrier) = match &inst.op {
            Op::StoreField { object, value, barrier, .. } => (Some(*object), *value, *barrier),
            Op::StoreElem { array, value, barrier, .. } | Op::ArrayPush { array, value, barrier } => {
                (Some(*array), *value, *barrier)
            }
            Op::StoreGlobal { value, .. }
            | Op::Return(Some(value))
            | Op::Throw(value)
            | Op::PromiseResolve { value: Some(value), .. }
            | Op::PromiseReject { error: value, .. } => (None, *value, true),
            _ => return Ok(()),
        };
        if self.stack.contains(&value) {
            return Err(format!("{value} points to the frame of the function, and it leaves it"));
        }
        let needs_barrier = target.is_some_and(|t| self.may_be_in_heap(t)) && is_collected(value);
        if needs_barrier && !barrier {
            return Err(format!("the store of {value} needs a barrier"));
        }
        Ok(())
    }
}
