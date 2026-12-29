//! The operations over the elements of an array that a `native.ts` of `std/` asks for (023): none of
//! their places is checked. What calls them keeps each place inside the array.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};

/// The names of the functions.
pub(crate) const OPERATIONS: [&str; 6] = ["cloneList", "elementAt", "firstPlaces", "lengthOf", "listWith", "putAt"];

impl FunctionCx<'_, '_> {
    /// The call of the function `name` with `args`.
    pub fn list_operation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let args = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        match (name, args.as_slice()) {
            ("lengthOf", [array]) => Ok(self.length(*array)),
            ("cloneList", [made, list]) => {
                let args = [*made, *list].map(|array| self.cast(array, &Type::Ptr)).to_vec();
                let copy = self.call_runtime("rt_clone_list", args);
                Ok(self.cast(copy, &self.ty(*list)))
            }
            ("elementAt", [array, at]) => {
                let Type::Array(element) = self.ty(*array) else {
                    return self.fail(span, "an element of a value that is not an array");
                };
                let at = self.list_place(*at, span)?;
                Ok(self.element(*array, at, &element))
            }
            ("firstPlaces", [array, length]) => {
                let length = self.list_place(*length, span)?;
                self.body.effect(Op::ArrayTruncate { array: *array, length });
                Ok(self.undefined())
            }
            ("putAt", [array, value, at]) => {
                let Type::Array(element) = self.ty(*array) else {
                    return self.fail(span, "an element of a value that is not an array");
                };
                let value = self.fitted(*value, &element, span)?;
                let at = self.list_place(*at, span)?;
                self.store_element(*array, at, value);
                Ok(self.undefined())
            }
            ("listWith", [capacity]) => {
                let element = self.cx.given(span).first().copied();
                let element = element.map(|ty| self.cx.value_type(ty, span)).transpose()?;
                let Some(element) = element else { return self.fail(span, "an array of elements of no type") };
                let region = self.cx.region_of(AllocationKind::Native, span)?;
                let capacity = self.list_place(*capacity, span)?;
                Ok(self.new_array(&element, capacity, region))
            }
            _ => self.fail(span, "an operation with other arguments"),
        }
    }

    /// A place in an array as an integer: `std/lang` gives it as a `number`.
    pub fn list_place(&mut self, at: Value, span: Span) -> Lower<Value> {
        if self.ty(at) == Type::F64 { Ok(self.whole(at)) } else { self.convert(at, &Type::I64, span) }
    }
}
