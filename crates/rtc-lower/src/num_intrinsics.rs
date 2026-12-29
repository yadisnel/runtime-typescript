//! The functions of `std/num/native.ts` (022 FR-003): the conversions between numbers and the operations on integers,
//! each compiled for the types that its call gives it.

use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Overflow, UnaryOp};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::numeric::Native;

use crate::context::{FunctionCx, Lower};
use crate::integers::{is_unsigned, native_of};

/// The names of the functions.
pub(crate) const OPERATIONS: [&str; 18] = [
    "addOrNull",
    "addWrapping",
    "bytesReversed",
    "fitting",
    "greatestOf",
    "leastOf",
    "mulOrNull",
    "mulWrapping",
    "nearest",
    "onesOf",
    "quotientOf",
    "remainderOf",
    "rotated",
    "subOrNull",
    "subWrapping",
    "wrapped",
    "zerosAfter",
    "zerosBefore",
];

/// 2^64, how many integers of 64 bits there are.
const COUNT_OF_LONGS: f64 = 18_446_744_073_709_551_616.0;

fn is_unsigned_type(ty: &Type) -> bool {
    native_of(ty).is_some_and(is_unsigned)
}

/// The width of an integer type.
fn width(ty: &Type) -> u32 {
    ty.int_bits().unwrap_or(i64::BITS)
}

/// The least and the greatest integer of a type, each with the sign that its highest bit gives it.
fn limits(ty: &Type) -> [i64; 2] {
    let unused = i64::BITS - width(ty);
    if is_unsigned_type(ty) { [0, -1] } else { [i64::MIN >> unused, i64::MAX >> unused] }
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of [`OPERATIONS`].
    pub fn num_operation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        // Each one ends its type arguments with the type that it gives or works on.
        let Some(target) = self.cx.given(span).last().copied() else {
            return self.fail(span, format!("`{name}` with no type"));
        };
        let ty = self.cx.value_type(target, span)?;
        let mut values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        // The others take a `T`, which a narrower integer widens to.
        if !matches!(name, "fitting" | "wrapped" | "nearest") {
            let given = if name == "rotated" { 1 } else { values.len() };
            for value in values.iter_mut().take(given) {
                *value = self.convert(*value, &ty, span)?;
            }
        }
        match (name, values.as_slice()) {
            ("fitting", [value]) => {
                let result = self.cx.union(&[ty.clone(), Type::Null]);
                self.of_each_number(*value, &result, |f, number| f.fitting(number, (&ty, &result), span))
            }
            ("wrapped", [value]) => self.of_each_number(*value, &ty, |f, number| Ok(f.low_bits(number, &ty))),
            ("nearest", [value]) => self.of_each_number(*value, &ty, |f, number| Ok(f.widened(number, &ty))),
            ("leastOf", []) => Ok(self.int(ty.clone(), limits(&ty)[0])),
            ("greatestOf", []) => Ok(self.int(ty.clone(), limits(&ty)[1])),
            ("rotated", [value, count]) => {
                let count = self.count(*count, &ty);
                Ok(self.binary(BinaryOp::Rotl, *value, count, ty))
            }
            ("bytesReversed", [value]) => Ok(self.body.emit(Op::Unary { op: UnaryOp::Bswap, arg: *value }, ty)),
            (_, [value]) => {
                let op = match name {
                    "onesOf" => UnaryOp::Popcnt,
                    "zerosBefore" => UnaryOp::Clz,
                    _ => UnaryOp::Ctz,
                };
                let bits = self.body.emit(Op::Unary { op, arg: *value }, ty);
                Ok(self.low_bits(bits, &Type::I32))
            }
            (_, [left, right]) => self.integer_operation(name, &ty, [*left, *right], span),
            _ => self.fail(span, format!("`{name}` with other arguments")),
        }
    }

    /// What `each` gives for `value`, a number of one type or of several, as a `result`.
    fn of_each_number(
        &mut self,
        value: Value,
        result: &Type,
        mut each: impl FnMut(&mut Self, Value) -> Lower<Value>,
    ) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) => self.per_member(value, result, |f, inner, _| each(f, inner).map(Some)),
            _ => each(self, value),
        }
    }

    fn integer_operation(&mut self, name: &str, ty: &Type, args: [Value; 2], span: Span) -> Lower<Value> {
        let unsigned = is_unsigned_type(ty);
        let op = match name {
            "addOrNull" | "addWrapping" => IntOp::Add,
            "subOrNull" | "subWrapping" => IntOp::Sub,
            "mulOrNull" | "mulWrapping" => IntOp::Mul,
            "quotientOf" => IntOp::Div,
            _ => IntOp::Rem,
        };
        if name.ends_with("OrNull") {
            let result = self.cx.union(&[ty.clone(), Type::Null]);
            let Type::Union(union) = result else { return self.fail(span, "a result with no `null`") };
            return Ok(self.body.emit(Op::IntOrNull { union, op, unsigned, args }, result));
        }
        // The least integer divided by -1 is the only quotient that does not fit (004 FR-006).
        let checked = op == IntOp::Div && !self.cx.shared.options.release;
        let overflow = if checked { Overflow::Checked } else { Overflow::Wrapping };
        Ok(self.body.emit(Op::Int { op, overflow, unsigned, args }, ty.clone()))
    }

    /// `value` without its fraction as a `ty`, or `null` when `ty` does not hold it, in a `result`.
    fn fitting(&mut self, value: Value, (ty, result): (&Type, &Type), span: Span) -> Lower<Value> {
        let (fits, whole) = match self.native_of(value) {
            Some(native) if native.is_integer() => self.fitting_integer(value, ty, is_unsigned(native)),
            _ => self.fitting_float(value, ty),
        };
        let (join, out) = self.join(result.clone());
        let (inside, outside) = (self.body.block(), self.body.block());
        self.body.branch(fits, inside, outside);
        self.body.go_to(inside);
        let whole = self.convert(whole, result, span)?;
        self.body.jump_with(join, whole);
        self.body.go_to(outside);
        let null = self.body.emit(Op::Null, Type::Null);
        let null = self.convert(null, result, span)?;
        self.body.jump_with(join, null);
        self.body.go_to(join);
        Ok(out)
    }

    /// Whether `ty` holds an integer, and its low bits as a `ty`.
    fn fitting_integer(&mut self, value: Value, ty: &Type, unsigned: bool) -> (Value, Value) {
        let long = self.widened(value, &Type::I64);
        let low = self.low_integer(value, ty);
        let back = self.widened(low, &Type::I64);
        let same = self.compare(IntCond::Eq, back, long);
        if unsigned == is_unsigned_type(ty) {
            return (same, low);
        }
        // With a sign on one side only, the same 64 bits are two integers when the highest is 1.
        let zero = self.int(Type::I64, 0);
        let positive = self.compare(IntCond::Sge, long, zero);
        (self.binary(BinaryOp::Band, same, positive, Type::I1), low)
    }

    /// The same for a float, without its fraction.
    fn fitting_float(&mut self, value: Value, ty: &Type) -> (Value, Value) {
        let number = self.as_float(value);
        let whole = self.body.emit(Op::Unary { op: UnaryOp::Fwhole, arg: number }, Type::F64);
        let unsigned = is_unsigned_type(ty);
        let past = f64::powi(2.0, i32::try_from(width(ty) - u32::from(!unsigned)).unwrap_or_default());
        let (least, past) = (self.number(if unsigned { 0.0 } else { -past }), self.number(past));
        let (from, to) = (self.float(FloatCond::Ge, whole, least), self.float(FloatCond::Lt, whole, past));
        let fits = self.binary(BinaryOp::Band, from, to, Type::I1);
        let op = if unsigned { ConvertOp::Ftoui } else { ConvertOp::Ftosi };
        (fits, self.body.emit(Op::Convert { op, ty: ty.clone(), arg: whole }, ty.clone()))
    }

    /// The low bits of a number without its fraction, as many as a `ty` has.
    fn low_bits(&mut self, value: Value, ty: &Type) -> Value {
        if self.native_of(value).is_some_and(Native::is_integer) {
            return self.low_integer(value, ty);
        }
        let number = self.as_float(value);
        let integer = if width(ty) == i64::BITS { self.int64_of(number) } else { self.int32_of(number) };
        self.low_integer(integer, ty)
    }

    pub fn low_integer(&mut self, value: Value, ty: &Type) -> Value {
        if width(&self.ty(value)) <= width(ty) {
            return self.widened(value, ty);
        }
        self.body.emit(Op::Convert { op: ConvertOp::Trunc, ty: ty.clone(), arg: value }, ty.clone())
    }

    /// The `ToBigInt64` of ECMAScript for a `number`: 0 for a NaN and the infinities.
    fn int64_of(&mut self, number: Value) -> Value {
        let whole = self.body.emit(Op::Unary { op: UnaryOp::Fwhole, arg: number }, Type::F64);
        let size = self.body.emit(Op::Unary { op: UnaryOp::Fabs, arg: whole }, Type::F64);
        let past = self.number(COUNT_OF_LONGS / 2.0);
        let is_small = self.float(FloatCond::Lt, size, past);
        let to_int = |op, arg| Op::Convert { op, ty: Type::I64, arg };
        let near = move |f: &mut Self| f.body.emit(to_int(ConvertOp::Ftosi, whole), Type::I64);
        self.either(is_small, &Type::I64, near, |f| {
            let infinity = f.number(f64::INFINITY);
            let is_finite = f.float(FloatCond::Lt, size, infinity);
            let far = move |f: &mut Self| f.far_int64(whole);
            f.either(is_finite, &Type::I64, far, |f| f.int(Type::I64, 0))
        })
    }

    /// The low 64 bits of a whole number.
    fn far_int64(&mut self, whole: Value) -> Value {
        // Both steps are exact: what is left has as few digits as the number.
        let count = self.number(COUNT_OF_LONGS);
        let rest = self.binary(BinaryOp::Frem, whole, count, Type::F64);
        let zero = self.number(0.0);
        let is_negative = self.float(FloatCond::Lt, rest, zero);
        let above = move |f: &mut Self| f.binary(BinaryOp::Fadd, rest, count, Type::F64);
        let rest = self.either(is_negative, &Type::F64, above, |_| rest);
        self.body.emit(Op::Convert { op: ConvertOp::Ftoui, ty: Type::I64, arg: rest }, Type::I64)
    }
}
