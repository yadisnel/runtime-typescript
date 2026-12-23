//! Weak cells in compiled code (019 FR-005): the functions of `std/lang/native.ts` over them. A cell is an object of the
//! runtime (010 `contracts/layouts.md`), an `object` for the library.

use rtc_analysis::escape::Region as Decision;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};
use crate::types::any_closure;

/// The functions of `std/lang/native.ts` over weak cells.
pub(crate) const OPERATIONS: [&str; 4] = ["weakCell", "weakNotice", "weakValue", "weakDeref"];

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of [`OPERATIONS`].
    pub fn weak_operation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        match (name, args) {
            ("weakCell", [target, value, others @ ..]) => {
                let target = self.expr(target)?;
                let target = self.weak_target(target, span)?;
                let value = self.expr(value)?;
                let value = self.cast(value, &Type::Ptr);
                let notice = match others {
                    [notice, ..] => self.expr(notice)?,
                    [] => self.no_object(),
                };
                Ok(self.call_runtime("rt_weak_new", vec![target, value, notice]))
            }
            ("weakNotice", [function]) => {
                let function = self.expr(function)?;
                let function = self.cast(function, &any_closure());
                let ty = self.cx.adapter_env();
                let notice = self.alloc(ty, Decision::Heap);
                self.store_field(notice, 0, function);
                Ok(self.cast(notice, &Type::Ptr))
            }
            (_, [cell]) => {
                let function = if name == "weakDeref" { "rt_weak_deref" } else { "rt_weak_value" };
                let cell = self.expr(cell)?;
                let value = self.call_runtime(function, vec![cell]);
                self.value_of_cell(value, span)
            }
            _ => self.fail(span, format!("`{name}` with these arguments")),
        }
    }

    /// `null` where an object goes.
    fn no_object(&mut self) -> Value {
        let null = self.body.emit(Op::Null, Type::Null);
        self.cast(null, &Type::Ptr)
    }

    /// `value`, what a cell gave, as what the call at `span` returns: `undefined` when it is null.
    fn value_of_cell(&mut self, value: Value, span: Span) -> Lower<Value> {
        let Some(asked) = self.cx.given(span).first().copied() else {
            return self.fail(span, "a cell of an unknown value");
        };
        let ty = self.cx.value_type(asked, span)?;
        let result = self.cx.union(&[ty.clone(), Type::Undefined]);
        let (dead, live, end) = (self.body.block(), self.body.block(), self.body.block());
        let given = self.body.block_param(end, result.clone());
        let null = self.no_object();
        let is_dead = self.compare(IntCond::Eq, value, null);
        self.body.branch(is_dead, dead, live);
        self.body.go_to(dead);
        let nothing = self.undefined();
        let nothing = self.convert(nothing, &result, span)?;
        self.body.jump_with(end, nothing);
        self.body.go_to(live);
        let value = self.cast(value, &ty);
        let value = self.convert(value, &result, span)?;
        self.body.jump_with(end, value);
        self.body.go_to(end);
        Ok(given)
    }

    /// The object that dies when `value`, an object, a function or a symbol, can no longer be reached: for a function,
    /// its environment, and null when it has none.
    fn weak_target(&mut self, value: Value, span: Span) -> Lower<Value> {
        let ty = self.ty(value);
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.weak_target(inner, span);
        }
        if self.cx.is_view(&ty) {
            let seen = self.seen_through(value);
            return self.weak_target(seen, span);
        }
        match ty {
            Type::Union(_) => self.per_member(value, &Type::Ptr, |f, inner, _| f.weak_target(inner, span).map(Some)),
            Type::Closure(_) => self.function_environment(value, span),
            Type::Symbol => Ok(self.cast(value, &Type::Ptr)),
            ty if ty.is_object() => Ok(self.cast(value, &Type::Ptr)),
            // The type `{}` also takes the values that are no objects.
            _ => {
                let expected = self.string("object");
                self.call_runtime("rt_cast_fail", vec![expected]);
                Ok(self.never(Type::Ptr))
            }
        }
    }
}
