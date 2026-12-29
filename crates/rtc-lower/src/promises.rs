//! The functions of `std/lang/native.ts` over promises (019 T022): what `std/lang/promise.ts` makes the members of
//! `Promise` with.

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};
use crate::ssa::index;
use crate::thenables::Settling;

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
            ("listOf", [values]) => {
                let values = self.expr(values)?;
                self.list_from(values, span)
            }
            _ => self.of_thenables(name, args, span),
        }
    }

    /// The same for the functions about objects with a `then`.
    fn of_thenables(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        match (name, args) {
            ("promiseOf", [value]) => {
                let value = self.expr(value)?;
                self.promise_of(value, span)
            }
            ("adoptPromise", [promise, followers]) => {
                let promise = self.expr(promise)?;
                let followers = self.expr(followers)?;
                let args = [promise, followers].map(|object| self.cast(object, &Type::Ptr));
                self.call_runtime("rt_promise_adopt", args.to_vec());
                Ok(self.undefined())
            }
            ("followersOf", [promise]) => {
                let promise = self.expr(promise)?;
                let Some(list) = self.cx.given(span).first().copied() else {
                    return self.fail(span, "a list of an unknown type");
                };
                let list = self.cx.value_type(list, span)?;
                let promise = self.cast(promise, &Type::Ptr);
                let followers = self.call_runtime("rt_promise_followers", vec![promise]);
                self.unless_null(followers, &list, span)
            }
            ("forward", [made, value]) => {
                let made = self.expr(made)?;
                let value = self.expr(value)?;
                self.forward(made, value, span)
            }
            (_, args) => {
                for arg in args {
                    self.expr(arg)?;
                }
                Ok(self.undefined())
            }
        }
    }

    /// The promise that `value` is or that stands for it, as the call at `span` gives it: `undefined` for any other value.
    fn promise_of(&mut self, value: Value, span: Span) -> Lower<Value> {
        let Some(held) = self.cx.given(span).get(1).copied() else {
            return self.fail(span, "a promise of an unknown value");
        };
        let promise = Type::promise(self.cx.settled_type(held, span)?);
        let target = self.cx.union(&[promise.clone(), Type::Undefined]);
        let given = self.per_promise(value, (&target, span), &mut |f, given| {
            let given = match given {
                Settling::Promise(found) => f.promise_as(found, &promise, span)?,
                Settling::Plain(_) => f.undefined(),
            };
            f.convert(given, &target, span).map(Some)
        })?;
        given.map_or_else(|| self.fail(span, "a promise that nothing gives"), Ok)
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
            // The place of a `never`: its promise is always rejected, so nothing reads the list.
            let value = if field.ty == Type::Undefined && !self.cx.members(&held).contains(&Type::Undefined) {
                self.undefined()
            } else {
                let value = self.element(values, at, &held);
                self.convert(value, &field.ty, span)?
            };
            self.store_field(tuple, place, value);
        }
        Ok(tuple)
    }
}
