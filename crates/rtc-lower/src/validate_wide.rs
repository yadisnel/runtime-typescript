//! The integers of 64 bits in an `unknown` (048 FR-002): a number of the program, which has all its digits, or a
//! `bigint`, which is what the formats with integers of 64 bits give.

use rtc_analysis::json_schema::shown;
use rtc_analysis::validated::{Asked, Kind};
use rtc_ir::{Type, Value};
use rtc_swc::common::Span;
use rtc_types::numeric::Native;

use crate::context::{FunctionCx, Lower};
use crate::integers::ir_type;
use crate::validate_gen::{Issue, To};

/// Whether an integer of the type of `asked` may have more digits than a `number`.
pub(crate) fn wide(asked: &Asked) -> Option<Native> {
    match asked.kind {
        Kind::Native(native @ (Native::I64 | Native::U64)) => Some(native),
        _ => None,
    }
}

impl FunctionCx<'_, '_> {
    /// The low 64 bits of the `bigint` that `value`, an `unknown`, holds.
    fn low_of_bigint(&mut self, value: Value, native: Native) -> Value {
        let whole = self.payload(value, &Type::BigInt);
        let low = self.call_runtime("rt_bigint_low", vec![whole]);
        self.low_integer(low, &ir_type(native))
    }

    /// Checks that `value` is an integer of the type `native`, and gives the `number` nearest to it.
    pub fn wide_number(&mut self, value: Value, (asked, native): (&Asked, Native), to: To, span: Span) -> Lower<Value> {
        let (join, out) = self.join(Type::F64);
        let (long, other) = (self.body.block(), self.body.block());
        let is_long = self.holds(value, |member| *member == Type::BigInt);
        self.body.branch(is_long, long, other);
        self.body.go_to(long);
        let low = self.low_of_bigint(value, native);
        let whole = self.payload(value, &Type::BigInt);
        let [again, whole] = self.beside_bigint([low, whole]);
        let is_right = self.strict_equal(again, whole, span)?;
        self.require(is_right, to, Issue { code: "integer", expected: shown(&asked.kind), value })?;
        let number = self.as_float(low);
        self.body.jump_with(join, number);
        self.body.go_to(other);
        // The number nearest to the last integers of a type is past its end.
        let ty = ir_type(native);
        let (own, other) = (self.body.block(), self.body.block());
        let is_own = self.holds(value, |member| *member == ty);
        self.body.branch(is_own, own, other);
        self.body.go_to(own);
        let whole = self.payload(value, &ty);
        let number = self.as_float(whole);
        self.body.jump_with(join, number);
        self.body.go_to(other);
        let number = self.number_in(value, asked, to)?;
        self.body.jump_with(join, number);
        self.body.go_to(join);
        Ok(out)
    }

    /// The integer of the type `native` that `value`, which was checked, holds.
    pub fn wide_integer(&mut self, value: Value, native: Native, span: Span) -> Lower<Value> {
        let ty = ir_type(native);
        let (long, other) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        let is_long = self.holds(value, |member| *member == Type::BigInt);
        self.body.branch(is_long, long, other);
        self.body.go_to(long);
        let low = self.low_of_bigint(value, native);
        self.body.jump_with(join, low);
        self.body.go_to(other);
        let number = self.convert(value, &ty, span)?;
        self.body.jump_with(join, number);
        self.body.go_to(join);
        Ok(out)
    }
}
