//! The numbers of a value whose type is not known (`contracts/layouts.md`). A `number` holds the integers from -2^53
//! to 2^53, which it has one by one. Past them, an `i64` holds an integer of 64 bits that it has room for, and a `u64` the
//! rest. `===` and the keys of the collections compare the values, whichever of the three holds them.

use rtc_analysis::json_schema::exact;
use rtc_ir::inst::{BinaryOp as Bin, ConvertOp, FloatCond, IntCond};
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::numeric::Native;

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::integers::{ir_type, is_number, may_widen, native_of};
use crate::types::any_closure;

/// 2^53, the last integer up to which a `number` has them all.
const LAST_EXACT: i64 = 1 << 53;

/// Whether `ty` is that of the integers that an unknown value holds past 2^53.
pub(crate) fn is_long(ty: &Type) -> bool {
    matches!(ty, Type::I64 | Type::U64)
}

impl ModuleCx<'_> {
    /// Whether `ty` holds a number of any type: `unknown`, and what is left of it without `null` and `undefined`.
    pub fn takes_any_number(&self, ty: &Type) -> bool {
        let members = self.members(ty);
        matches!(ty, Type::Union(_))
            && [any_closure(), Type::F64, Type::I64, Type::U64].iter().all(|member| members.contains(member))
    }

    /// The type of `target` that takes a long integer of the type `member`, which `target` does not have.
    pub fn number_for(&self, member: &Type, target: &Type) -> Option<Type> {
        let members = self.members(target);
        if !is_long(member) || members.contains(member) {
            return None;
        }
        let takes = |to: &Type| members.contains(to) && (*to == Type::F64 || *member == Type::I64);
        [Type::F64, Type::U64].into_iter().find(takes)
    }
}

impl FunctionCx<'_, '_> {
    /// `value`, whose type is a member of the union `target`, as one.
    pub fn as_member(&mut self, value: Value, target: &Type) -> Value {
        let (Type::Union(union), Some(member)) = (target, self.member_index(target, &self.ty(value))) else {
            return value;
        };
        self.body.emit(Op::MakeUnion { union: *union, member, value }, target.clone())
    }

    /// `value`, a number of a native type, as a `target` that holds a number of any type. None for the others.
    pub fn number_as_unknown(&mut self, value: Value, target: &Type) -> Option<Value> {
        let native = self.native_of(value).filter(|_| self.cx.takes_any_number(target))?;
        if native.widens_to_number() {
            let number = self.as_float(value);
            return Some(self.as_member(number, target));
        }
        let ty = ir_type(native);
        let last = self.int(ty.clone(), LAST_EXACT);
        let is_exact = if ty == Type::U64 {
            self.compare(IntCond::Ule, value, last)
        } else {
            let first = self.int(ty, -LAST_EXACT);
            let (from, to) = (self.compare(IntCond::Sge, value, first), self.compare(IntCond::Sle, value, last));
            self.binary(Bin::Band, from, to, Type::I1)
        };
        let short = |f: &mut Self| {
            let number = f.as_float(value);
            f.as_member(number, target)
        };
        Some(self.either(is_exact, target, short, |f| f.long_as_unknown(value, target)))
    }

    /// The same for an integer past 2^53: an `i64` when it has room for it.
    fn long_as_unknown(&mut self, value: Value, target: &Type) -> Value {
        if self.ty(value) == Type::I64 {
            return self.as_member(value, target);
        }
        let (long, zero) = (self.widened(value, &Type::I64), self.int(Type::I64, 0));
        let fits = self.compare(IntCond::Sge, long, zero);
        self.either(fits, target, |f| f.as_member(long, target), |f| f.as_member(value, target))
    }

    /// Whether `value`, an `unknown`, is a number.
    pub fn is_any_number(&mut self, value: Value) -> Value {
        self.holds(value, is_number)
    }

    /// The `number` nearest to the one that `value`, an `unknown`, holds.
    pub fn number_held(&mut self, value: Value) -> Value {
        let is_float = self.holds(value, |member| *member == Type::F64);
        let long = |f: &mut Self| {
            let has_sign = f.holds(value, |member| *member == Type::I64);
            let nearest = |ty: Type| {
                move |f: &mut Self| {
                    let long = f.payload(value, &ty);
                    f.as_float(long)
                }
            };
            f.either(has_sign, &Type::F64, nearest(Type::I64), nearest(Type::U64))
        };
        self.either(is_float, &Type::F64, |f| f.payload(value, &Type::F64), long)
    }

    /// `inner`, the member of the type `member` that an `unknown` holds, as a `target`, which takes the members
    /// `shared` as they are. A long integer becomes a number that `target` has, and throws when it has none for it. None
    /// for a member that the value cannot hold.
    pub fn member_as(
        &mut self,
        (inner, member): (Value, &Type),
        (target, shared): (&Type, &[Type]),
        span: Span,
    ) -> Lower<Option<Value>> {
        if is_long(member) && self.cx.takes_any_number(target) {
            return Ok(Some(self.as_member(inner, target)));
        }
        if let Some(to) = self.cx.number_for(member, target) {
            let number = self.widened(inner, &to);
            return self.convert(number, target, span).map(Some);
        }
        if shared.contains(member) {
            return self.convert(inner, target, span).map(Some);
        }
        let native = self.cx.members(target).iter().find_map(native_of);
        if let Some(native) = native.filter(|_| is_long(member)) {
            let shown = self.string(native.name());
            self.call_runtime("rt_cast_fail", vec![shown]);
        }
        Ok(None)
    }

    /// Whether `value`, a number that an `unknown` holds, is one of the native type `ty`. None when it is held as one, when
    /// `ty` is no native type, and for a long integer and a type that has no room for any.
    pub fn is_native(&mut self, value: Value, ty: &Type) -> Option<Value> {
        let held = self.ty(value);
        let native = native_of(ty).filter(|_| held != *ty)?;
        match held {
            Type::F64 => Some(self.is_float_native(value, native)),
            Type::I64 if *ty == Type::U64 => {
                let zero = self.int(Type::I64, 0);
                Some(self.compare(IntCond::Sge, value, zero))
            }
            _ => None,
        }
    }

    fn is_float_native(&mut self, value: Value, native: Native) -> Value {
        if let Some((least, greatest)) = native.range() {
            return self.is_whole(value, (exact(least), exact(greatest + 1)));
        }
        let single = self.convert_op(ConvertOp::Ftrunc, value, Type::F32);
        let again = self.as_float(single);
        let is_same = self.float(FloatCond::Eq, again, value);
        let is_equal = self.float(FloatCond::Eq, value, value);
        let is_nan = self.not(is_equal);
        self.binary(Bin::Bor, is_same, is_nan, Type::I1)
    }

    /// `value`, a number, as the `kept` that it was shown as an `unknown` of; throws when `kept` has no room for it.
    pub fn number_back(&mut self, value: Value, kept: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(value);
        let (join, out) = self.join(kept.clone());
        for to in self.cx.members(kept).into_iter().filter(is_number) {
            if from != Type::F64 && may_widen(&from, &to) {
                let number = self.widened(value, &to);
                let number = self.convert(number, kept, span)?;
                self.body.jump_with(join, number);
                self.body.go_to(join);
                return Ok(out);
            }
            let Some(is_one) = self.is_native(value, &to) else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(is_one, yes, next);
            self.body.go_to(yes);
            let number = self.widened(value, &to);
            let number = self.convert(number, kept, span)?;
            self.body.jump_with(join, number);
            self.body.go_to(next);
        }
        self.never_fits(kept);
        self.body.go_to(join);
        Ok(out)
    }
}
