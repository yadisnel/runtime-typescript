//! The check that no pointer to an arena enters the heap (008 FR-006, 009 FR-014): the write barrier makes it, so every
//! store of a value the collector follows has one, in every build. A store into an object that this function has just
//! made in its frame or in the arena needs none, since it is not in the heap.

use rtc_ir::{Op, Type, Value};

use crate::array_views::may_show;
use crate::context::FunctionCx;

impl FunctionCx<'_, '_> {
    /// Stores `value` in the field `field` of `object`.
    pub fn store_field(&mut self, object: Value, field: u32, value: Value) {
        let barrier = self.needs_barrier(object, value);
        self.body.effect(Op::StoreField { object, field, value, barrier });
    }

    /// Stores `value` in the element `field` of `tuple`, which may be shown as one of wider elements.
    pub fn store_position(&mut self, tuple: Value, field: u32, value: Value) {
        let barrier = self.needs_barrier(tuple, value);
        let op = Op::StoreField { object: tuple, field, value, barrier };
        if may_show(self.body.type_of(value)) { self.body.checked_store(op) } else { self.body.effect(op) }
    }

    /// Stores `value` at `index`, inside `array`.
    pub fn store_element(&mut self, array: Value, index: Value, value: Value) {
        let barrier = self.needs_barrier(array, value);
        self.body.effect(Op::StoreElem { array, index, value, barrier });
    }

    /// Adds `value` at the end of `array`.
    pub fn push(&mut self, array: Value, value: Value) {
        let barrier = self.needs_barrier(array, value);
        self.body.effect(Op::ArrayPush { array, value, barrier });
    }

    /// `object` seen as a `ty`, unchecked.
    pub fn cast(&mut self, value: Value, ty: &Type) -> Value {
        if self.ty(value) == *ty {
            return value;
        }
        let op = rtc_ir::inst::ConvertOp::Cast;
        let seen = self.body.emit(Op::Convert { op, ty: ty.clone(), arg: value }, ty.clone());
        if self.local.contains(&value) {
            self.local.insert(seen);
        }
        seen
    }

    fn needs_barrier(&self, object: Value, value: Value) -> bool {
        !self.local.contains(&object) && self.cx.out.is_collected(self.body.type_of(value))
    }
}
