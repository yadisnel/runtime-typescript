//! The functions of `std/lang/native.ts` over promises (019 T022): what `std/lang/promise.ts` makes the members of
//! `Promise` with.

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};
use crate::ssa::index;

impl FunctionCx<'_, '_> {
    /// The call at `span` of the function `name` with `args`.
    pub fn of_promises(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        match (name, args) {
            ("pendingPromise", []) => {
                let Some(value) = self.cx.given(span).first().copied() else {
                    return self.fail(span, "a promise of an unknown value");
                };
                let ty = self.cx.settled_type(value, span)?;
                let region = self.cx.region_of(rtc_analysis::escape::ops::AllocationKind::Native, span)?;
                let region = crate::awaits::place(region);
                Ok(self.body.emit(Op::PromiseNew { region, ty: ty.clone() }, Type::promise(ty)))
            }
            ("fulfilPromise", [promise, value]) => {
                let promise = self.expr(promise)?;
                let value = self.expr(value)?;
                let Type::Promise(held) = self.ty(promise) else {
                    return self.fail(span, "a value that is no promise");
                };
                let value = if *held == Type::Void { None } else { Some(self.convert(value, &held, span)?) };
                self.body.effect(Op::PromiseResolve { promise, value });
                Ok(self.undefined())
            }
            ("rejectPromise", [promise, error]) => {
                let promise = self.expr(promise)?;
                let error = self.expr(error)?;
                // It is an `Error`, so the member of `unknown` that holds an object.
                let error = if let Type::Union(_) = self.ty(error) { self.payload(error, &Type::Ptr) } else { error };
                let error = self.cast(error, &Type::Ptr);
                self.body.effect(Op::PromiseReject { promise, error });
                Ok(self.undefined())
            }
            ("isPromise", [value]) => {
                let value = self.expr(value)?;
                self.is_promise(value)
            }
            ("listOf", [values]) => {
                let values = self.expr(values)?;
                self.list_from(values, span)
            }
            (_, args) => {
                for arg in args {
                    self.expr(arg)?;
                }
                Ok(self.undefined())
            }
        }
    }

    /// Whether `value` is a promise.
    fn is_promise(&mut self, value: Value) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) if self.has_promise(value) => self.per_member(value, &Type::I1, |f, inner, _| {
                let is_one = matches!(f.ty(inner), Type::Promise(_));
                Ok(Some(f.boolean(is_one)))
            }),
            ty => Ok(self.boolean(matches!(ty, Type::Promise(_)))),
        }
    }

    /// The array or the tuple that the call at `span` gives, with the elements of the array `values`.
    fn list_from(&mut self, values: Value, span: Span) -> Lower<Value> {
        let target = self.cx.given(span).get(1).copied();
        let Some(target) = target.map(|ty| self.cx.value_type(ty, span)).transpose()? else {
            return self.fail(span, "a list of an unknown type");
        };
        let Type::Struct(shape) = target else { return self.convert(values, &target, span) };
        let Type::Array(held) = self.ty(values) else { return self.fail(span, "a value that is no array") };
        let region = self.cx.region_of(rtc_analysis::escape::ops::AllocationKind::Native, span)?;
        let tuple = self.alloc(target, region);
        let fields = self.cx.out.shapes[shape as usize].fields.clone();
        for (place, field) in fields.iter().enumerate() {
            let place = index(place);
            let at = self.int(Type::I64, i64::from(place));
            let value = self.element(values, at, &held);
            let value = self.convert(value, &field.ty, span)?;
            self.store_field(tuple, place, value);
        }
        Ok(tuple)
    }
}
