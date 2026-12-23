//! The members of an array called on a tuple (019 FR-017): the function of the library takes an array with the elements,
//! and those that it changes go back to the tuple.

use rtc_analysis::escape::Region;
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::lang_kinds::is_change;

use crate::context::{FunctionCx, Lower};
use crate::kinds::{Called, Kind};
use crate::ssa::index;

/// The members that change the elements of an array and not how many it has.
const KEEP_LENGTH: [&str; 4] = ["copyWithin", "fill", "reverse", "sort"];

impl<'m, 'a> FunctionCx<'m, 'a> {
    /// The call when the receiver is `tuple`.
    pub fn call_of_tuple(&mut self, tuple: Value, kind: &Kind, called: &Called<'_, 'm, 'a>) -> Lower<Value> {
        let (span, is_change) = (called.arguments.span, is_change(&called.name));
        let symbol = kind.symbol.filter(|_| !is_change || KEEP_LENGTH.contains(&called.name.as_str()));
        let Some(symbol) = symbol else {
            return self.fail(span, format!("`{}` on a tuple, which changes how many elements it has", called.name));
        };
        let (function, ty) = self.function_named(symbol, (&kind.given, None), span)?;
        let signature = self.cx.signature_of(ty, span)?;
        let Some(Type::Array(element)) = signature.params.first() else { return self.fail(span, "a call on a tuple") };
        let list = self.elements_of_tuple(tuple, element, span)?;
        let args = self.args_after(Some(list), called.arguments, self.cx.has_rest(ty), &signature.params)?;
        let is_void = signature.ret == Type::Void;
        let given = self.call_op(Op::Call { function, args }, signature.ret);
        if is_change {
            self.back_in_tuple(tuple, (list, element), span)?;
            if self.cx.members(&called.result).contains(&self.ty(tuple)) {
                return self.convert(tuple, &called.result, span);
            }
        }
        let given = if is_void { self.undefined() } else { given };
        self.of_library_as(given, &called.result, span)
    }

    /// An array of `element` with the elements of `tuple`.
    pub fn elements_of_tuple(&mut self, tuple: Value, element: &Type, span: Span) -> Lower<Value> {
        let values = self.positions(tuple, span)?;
        let length = self.int(Type::I64, i64::from(index(values.len())));
        let list = self.new_array(element, length, Region::Heap);
        for value in values {
            self.append_value(list, value, span)?;
        }
        Ok(list)
    }

    /// Writes the elements of `list` in `tuple`; one that its place has no room for throws before any is written.
    fn back_in_tuple(&mut self, tuple: Value, (list, element): (Value, &Type), span: Span) -> Lower<()> {
        let ty = self.ty(tuple);
        let mut values = Vec::new();
        for at in 0..self.cx.tuple_size(&ty).unwrap_or_default() {
            let place = self.int(Type::I64, i64::from(index(at)));
            let value = self.element(list, place, element);
            values.push(self.given_back(value, &self.cx.field_of(&ty, at), span)?);
        }
        self.cx.note_tuple_write(&ty, span);
        for (at, value) in values.into_iter().enumerate() {
            self.store_position(tuple, index(at), value);
        }
        Ok(())
    }
}
