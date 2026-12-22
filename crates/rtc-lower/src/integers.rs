//! The native numeric types (004 FR-004, FR-005, FR-007, FR-009): their constants, the conversions between them and
//! their operators. The IR has one type for the integers of a width, so what a value is, signed or not, comes from the
//! checker's type of the expression it was read from.

use rtc_ir::inst::{BinaryOp as Bin, ConvertOp, FloatCond, IntCond, IntOp, UnaryOp as Un};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{BinaryOp, Expr};
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId};
use rtc_types::numeric::{Literal, Native, Outcome, literal_of, operate};

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower, ModuleCx};

/// 2^63, the first number past an `i64`.
const PAST_SIGNED: f64 = 9_223_372_036_854_775_808.0;
/// 2^64, the first number past a `u64`.
const PAST_UNSIGNED: f64 = 18_446_744_073_709_551_616.0;

/// The IR type of a native type.
pub(crate) fn ir_type(native: Native) -> Type {
    match native {
        Native::U8 => Type::I8,
        Native::I32 | Native::U32 => Type::I32,
        Native::I64 | Native::U64 => Type::I64,
        Native::F32 => Type::F32,
    }
}

pub(crate) fn is_unsigned(native: Native) -> bool {
    matches!(native, Native::U8 | Native::U32 | Native::U64)
}

/// Whether `ty` is the type of a number of the program, native or not.
pub(crate) fn is_number(ty: &Type) -> bool {
    matches!(ty, Type::I8 | Type::I32 | Type::I64 | Type::F32 | Type::F64)
}

/// The type of `ty` when nothing says that it is an unsigned one.
fn signed(ty: &Type) -> Option<Native> {
    match ty {
        Type::I8 => Some(Native::U8),
        Type::I32 => Some(Native::I32),
        Type::I64 => Some(Native::I64),
        Type::F32 => Some(Native::F32),
        _ => None,
    }
}

/// The conditions of a comparison: on floats, and on integers with a sign and without.
fn conditions(op: BinaryOp) -> Option<(FloatCond, IntCond, IntCond)> {
    Some(match op {
        BinaryOp::Lt => (FloatCond::Lt, IntCond::Slt, IntCond::Ult),
        BinaryOp::LtEq => (FloatCond::Le, IntCond::Sle, IntCond::Ule),
        BinaryOp::Gt => (FloatCond::Gt, IntCond::Sgt, IntCond::Ugt),
        BinaryOp::GtEq => (FloatCond::Ge, IntCond::Sge, IntCond::Uge),
        BinaryOp::EqEqEq => (FloatCond::Eq, IntCond::Eq, IntCond::Eq),
        _ => return None,
    })
}

/// The comparison that holds for `b, a` when `op` does for `a, b`.
fn flipped(op: BinaryOp) -> BinaryOp {
    match op {
        BinaryOp::Lt => BinaryOp::Gt,
        BinaryOp::LtEq => BinaryOp::GtEq,
        BinaryOp::Gt => BinaryOp::Lt,
        BinaryOp::GtEq => BinaryOp::LtEq,
        op => op,
    }
}

impl ModuleCx<'_> {
    /// The native types among the members of `ty`.
    pub fn natives_in(&self, ty: TypeId) -> Vec<Native> {
        let types = self.shared.types.borrow();
        let parts = types.members(ty).into_iter().flat_map(|member| types.conjuncts(member));
        parts
            .filter_map(|part| if let Checked::Native(native) = types.get(part) { Some(*native) } else { None })
            .collect()
    }
}

impl FunctionCx<'_, '_> {
    /// Remembers which native types `value`, of the checker's type `ty`, can hold.
    pub fn note(&mut self, value: Value, ty: TypeId) {
        let natives = self.cx.natives_in(ty);
        if !natives.is_empty() {
            self.natives.insert(value, natives);
        }
    }

    /// The same for the value of `expr`.
    pub fn note_expr(&mut self, value: Value, expr: &Expr) {
        if let Some(ty) = self.cx.program().type_of(self.cx.file, expr) {
            let ty = self.cx.concrete(ty);
            self.note(value, ty);
        }
    }

    /// The native type of `value`, `None` for a `number`.
    pub fn native_of(&self, value: Value) -> Option<Native> {
        self.native_among(value, self.natives.get(&value).map_or(&[], Vec::as_slice))
    }

    /// The same for a value that has one of the types `types`, which it remembers.
    pub fn native_known(&mut self, value: Value, types: &[TypeId]) -> Option<Native> {
        let natives: Vec<Native> = types.iter().flat_map(|ty| self.cx.natives_in(*ty)).collect();
        if !natives.is_empty() {
            self.natives.insert(value, natives);
        }
        self.native_of(value)
    }

    fn native_among(&self, value: Value, known: &[Native]) -> Option<Native> {
        let ty = self.body.type_of(value);
        known.iter().copied().find(|native| ir_type(*native) == *ty).or_else(|| signed(ty))
    }

    /// The value of the literal `expr` when it is one of a native type.
    pub fn native_literal(&mut self, expr: &Expr) -> Option<Value> {
        let literal = literal_of(expr)?;
        let ty = self.cx.program().type_of(self.cx.file, expr)?;
        let native = self.cx.natives_in(self.cx.concrete(ty)).first().copied()?;
        let ty = ir_type(native);
        Some(match literal {
            Literal::Integer(value) if native.is_integer() => {
                // A constant is written with the sign its highest bit gives it.
                let bits = i64::try_from(value).ok().or_else(|| u64::try_from(value).ok().map(u64::cast_signed))?;
                let unused = i64::BITS - ty.int_bits().unwrap_or(i64::BITS);
                self.int(ty, bits << unused >> unused)
            }
            _ => {
                let number = self.number(rtc_types::numeric::number_of(expr)?);
                self.convert_op(ConvertOp::Ftrunc, number, Type::F32)
            }
        })
    }

    fn convert_op(&mut self, op: ConvertOp, arg: Value, ty: Type) -> Value {
        self.body.emit(Op::Convert { op, ty: ty.clone(), arg }, ty)
    }

    /// `value`, a number of any type, as a `number`: the nearest one for an integer of 64 bits.
    pub fn as_float(&mut self, value: Value) -> Value {
        match self.native_of(value) {
            None => value,
            Some(Native::F32) => self.convert_op(ConvertOp::Fext, value, Type::F64),
            Some(native) => {
                let op = if is_unsigned(native) { ConvertOp::Uitof } else { ConvertOp::Sitof };
                self.convert_op(op, value, Type::F64)
            }
        }
    }

    /// `value`, a number of a type that widens to `to`, as one.
    pub fn widened(&mut self, value: Value, to: &Type) -> Value {
        let from = self.native_of(value);
        match (self.ty(value), to) {
            (ty, to) if ty == *to => value,
            (_, Type::F64) => self.as_float(value),
            (_, Type::F32) => {
                let number = self.as_float(value);
                self.convert_op(ConvertOp::Ftrunc, number, Type::F32)
            }
            // A `number` comes here only as a literal type, whose value the checker found in range.
            (Type::F64, Type::I64) => self.long_of(value),
            (Type::F64, to) => {
                let long = self.whole(value);
                self.convert_op(ConvertOp::Trunc, long, to.clone())
            }
            _ => {
                let op = if from.is_some_and(is_unsigned) { ConvertOp::Uext } else { ConvertOp::Sext };
                self.convert_op(op, value, to.clone())
            }
        }
    }

    /// The 64 bits of a whole `number` in the range of an `i64` or of a `u64`.
    fn long_of(&mut self, value: Value) -> Value {
        let past = self.number(PAST_SIGNED);
        let small = self.float(FloatCond::Lt, value, past);
        self.either(small, &Type::I64, |f| f.whole(value), |f| f.convert_op(ConvertOp::Ftoui, value, Type::I64))
    }

    /// The `ty` that `then` gives when `condition` holds, and the one of `otherwise` when it does not.
    pub fn either(
        &mut self,
        condition: Value,
        ty: &Type,
        then: impl FnOnce(&mut Self) -> Value,
        otherwise: impl FnOnce(&mut Self) -> Value,
    ) -> Value {
        let (yes, no) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        self.body.branch(condition, yes, no);
        self.body.go_to(yes);
        let value = then(self);
        self.body.jump_with(join, value);
        self.body.go_to(no);
        let value = otherwise(self);
        self.body.jump_with(join, value);
        self.body.go_to(join);
        out
    }

    /// `value`, a number, as a `target` that has numbers of other types; `None` when this is no conversion of numbers.
    pub fn converted_number(&mut self, value: Value, target: &Type, span: Span) -> Lower<Option<Value>> {
        let from = self.ty(value);
        if !is_number(&from) {
            return Ok(None);
        }
        let members = self.cx.members(target);
        if members.contains(&from) || !members.iter().any(is_number) {
            return Ok(None);
        }
        let native = self.native_of(value);
        let holds = |to: &Type| match (native, to) {
            (Some(from), Type::F64) => from.widens_to_number(),
            // The checker accepted the conversion, so a type of integers with this width has the sign it needs.
            (None | Some(Native::U8), to) => is_number(to),
            (Some(from), to) => from.is_integer() && *to == Type::I64,
        };
        let order = [Type::I32, Type::I64, Type::F32, Type::F64, Type::I8];
        let Some(to) = order.into_iter().find(|to| members.contains(to) && holds(to)) else {
            let name = native.map_or("number", Native::name);
            return self.fail(span, format!("a value of type `{name}` where its type is not known"));
        };
        let number = self.widened(value, &to);
        self.convert(number, target, span).map(Some)
    }

    /// The text of a native number: the digits of an integer, all of them.
    pub fn text_of_native(&mut self, value: Value, types: &[TypeId], region: i64) -> Value {
        let known: Vec<Native> = types.iter().flat_map(|ty| self.cx.natives_in(*ty)).collect();
        if !self.natives.contains_key(&value) && !known.is_empty() {
            self.natives.insert(value, known);
        }
        let native = self.native_of(value);
        if native == Some(Native::U64) {
            let zero = self.int(Type::I64, 0);
            let fits = self.compare(IntCond::Sge, value, zero);
            return self.either(fits, &Type::Str, |f| f.digits(value, region), |f| f.long_digits(value, region));
        }
        let long = self.widened(value, &Type::I64);
        self.digits(long, region)
    }

    fn digits(&mut self, long: Value, region: i64) -> Value {
        let region = self.int(Type::I8, region);
        self.call_runtime("rt_integer_to_string", vec![long, region])
    }

    /// The digits of a `u64` past the largest `i64`: the last one apart.
    fn long_digits(&mut self, value: Value, region: i64) -> Value {
        let ten = self.int(Type::I64, 10);
        let part = |f: &mut Self, op| {
            let args = [value, ten];
            let overflow = rtc_ir::inst::Overflow::Wrapping;
            f.body.emit(Op::Int { op, overflow, unsigned: true, args }, Type::I64)
        };
        let (rest, last) = (part(self, IntOp::Div), part(self, IntOp::Rem));
        let (rest, last) = (self.digits(rest, REGION_HEAP), self.digits(last, REGION_HEAP));
        self.join_text(rest, last, region)
    }

    /// `left op right` when both are numbers and one is native.
    pub fn native_operator(&mut self, op: BinaryOp, left: Value, right: Value, span: Span) -> Lower<Option<Value>> {
        let (a, b) = (self.ty(left), self.ty(right));
        if !is_number(&a) || !is_number(&b) || (a == Type::F64 && b == Type::F64) {
            return Ok(None);
        }
        if op == BinaryOp::NotEqEq {
            let equal = self.compare_numbers(BinaryOp::EqEqEq, left, right);
            return Ok(equal.map(|equal| self.not(equal)));
        }
        if conditions(op).is_some() {
            return Ok(self.compare_numbers(op, left, right));
        }
        let (from, by) = (self.native_of(left), self.native_of(right));
        match operate(op, from, by) {
            Outcome::Native(Native::F32) => self.single(op, left, right, span).map(Some),
            Outcome::Native(native) => self.integer(op, native, [left, right], span).map(Some),
            Outcome::Number => {
                let (left, right) = (self.as_float(left), self.as_float(right));
                self.numeric(op, left, right, span).map(Some)
            }
            Outcome::Mixed => self.fail(span, format!("`{}` on these numbers", op.as_str())),
        }
    }

    /// An operator on two numbers that gives an `f32`.
    fn single(&mut self, op: BinaryOp, left: Value, right: Value, span: Span) -> Lower<Value> {
        let float = match op {
            BinaryOp::Add => Some(Bin::Fadd),
            BinaryOp::Sub => Some(Bin::Fsub),
            BinaryOp::Mul => Some(Bin::Fmul),
            BinaryOp::Div => Some(Bin::Fdiv),
            _ => None,
        };
        if let Some(float) = float {
            let (left, right) = (self.widened(left, &Type::F32), self.widened(right, &Type::F32));
            return Ok(self.binary(float, left, right, Type::F32));
        }
        // The remainder of two numbers of 24 bits has no more bits than they do.
        let (left, right) = (self.as_float(left), self.as_float(right));
        let out = self.numeric(op, left, right, span)?;
        Ok(self.convert_op(ConvertOp::Ftrunc, out, Type::F32))
    }

    /// An operator on integers that gives a `native`.
    fn integer(&mut self, op: BinaryOp, native: Native, [left, right]: [Value; 2], span: Span) -> Lower<Value> {
        let ty = ir_type(native);
        let left = self.widened(left, &ty);
        let shift = match op {
            BinaryOp::LShift => Some(Bin::Ishl),
            BinaryOp::RShift if !is_unsigned(native) => Some(Bin::Sshr),
            BinaryOp::RShift | BinaryOp::ZeroFillRShift => Some(Bin::Ushr),
            _ => None,
        };
        if let Some(shift) = shift {
            let count = self.count(right, &ty);
            return Ok(self.binary(shift, left, count, ty));
        }
        let right = self.widened(right, &ty);
        let bits = match op {
            BinaryOp::BitAnd => Bin::Band,
            BinaryOp::BitOr => Bin::Bor,
            BinaryOp::BitXor => Bin::Bxor,
            _ => return self.checked_arithmetic(op, native, [left, right], span),
        };
        Ok(self.binary(bits, left, right, ty))
    }

    /// How many bits to shift a `ty` by: the low bits of `value`, which the shift takes modulo the width.
    fn count(&mut self, value: Value, ty: &Type) -> Value {
        let from = match self.ty(value) {
            Type::F64 | Type::F32 => {
                let number = self.as_float(value);
                self.int32_of(number)
            }
            _ => value,
        };
        let bits = |ty: &Type| ty.int_bits().unwrap_or_default();
        match bits(&self.ty(from)).cmp(&bits(ty)) {
            std::cmp::Ordering::Equal => from,
            std::cmp::Ordering::Less => self.convert_op(ConvertOp::Uext, from, ty.clone()),
            std::cmp::Ordering::Greater => self.convert_op(ConvertOp::Trunc, from, ty.clone()),
        }
    }

    /// A 1 of the type of `value`, when it is a native one.
    pub fn native_one(&mut self, value: Value) -> Option<Value> {
        let native = self.native_of(value)?;
        let one = if native.is_integer() {
            self.int(ir_type(native), 1)
        } else {
            let one = self.number(1.0);
            self.convert_op(ConvertOp::Ftrunc, one, Type::F32)
        };
        self.natives.insert(one, vec![native]);
        Some(one)
    }

    /// `-value`, `+value` or `~value` of a native number.
    pub fn native_unary(&mut self, op: rtc_swc::ast::UnaryOp, value: Value, span: Span) -> Lower<Option<Value>> {
        use rtc_swc::ast::UnaryOp;
        let Some(native) = self.native_of(value) else { return Ok(None) };
        Ok(Some(match op {
            UnaryOp::Plus => value,
            UnaryOp::Minus if native == Native::F32 => {
                self.body.emit(Op::Unary { op: Un::Fneg, arg: value }, Type::F32)
            }
            UnaryOp::Minus => {
                let zero = self.int(ir_type(native), 0);
                self.checked_arithmetic(BinaryOp::Sub, native, [zero, value], span)?
            }
            UnaryOp::Tilde if native.is_integer() => {
                let ty = ir_type(native);
                self.body.emit(Op::Unary { op: Un::Bnot, arg: value }, ty)
            }
            _ => return Ok(None),
        }))
    }

    /// The operands of an operator on a `bigint` and a native number, which is compared as a `number` when it is one
    /// exactly and as a `bigint` when it has 64 bits.
    pub fn beside_bigint(&mut self, args: [Value; 2]) -> [Value; 2] {
        if !args.iter().any(|arg| self.ty(*arg) == Type::BigInt) {
            return args;
        }
        args.map(|arg| match self.native_of(arg) {
            Some(native) if native.widens_to_number() => self.as_float(arg),
            Some(_) => {
                let digits = self.text_of_native(arg, &[], REGION_HEAP);
                let region = self.int(Type::I8, REGION_HEAP);
                self.call_runtime("rt_bigint_from_string", vec![digits, region])
            }
            None => arg,
        })
    }

    /// Whether a native number is neither 0 nor NaN.
    pub fn native_truth(&mut self, value: Value, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::F32 => {
                let number = self.as_float(value);
                self.truthy(number, span)
            }
            ty => {
                let zero = self.int(ty, 0);
                Ok(self.compare(IntCond::Ne, value, zero))
            }
        }
    }

    /// A comparison of two numbers by their exact values.
    fn compare_numbers(&mut self, op: BinaryOp, left: Value, right: Value) -> Option<Value> {
        let (float, with_sign, without) = conditions(op)?;
        let integer = |native: Option<Native>| native.filter(|native| native.is_integer());
        let (a, b) = (integer(self.native_of(left)), integer(self.native_of(right)));
        if let (Some(a), Some(b)) = (a, b) {
            let Some(common) = a.common(b).filter(|common| common.is_integer()) else {
                let signed_first = !is_unsigned(a);
                return Some(self.across_signs(op, left, right, signed_first));
            };
            let (left, right) = (self.widened(left, &ir_type(common)), self.widened(right, &ir_type(common)));
            return Some(self.compare(if is_unsigned(common) { without } else { with_sign }, left, right));
        }
        let long = |native: Option<Native>| native.filter(|native| !native.widens_to_number());
        if let Some(native) = long(a) {
            let right = self.as_float(right);
            return self.compare_long(op, left, right, native);
        }
        if let Some(native) = long(b) {
            let left = self.as_float(left);
            return self.compare_long(flipped(op), right, left, native);
        }
        let (left, right) = (self.as_float(left), self.as_float(right));
        Some(self.float(float, left, right))
    }

    /// A comparison of an integer with a sign and one of 64 bits without: a negative one is below any of the other.
    fn across_signs(&mut self, op: BinaryOp, left: Value, right: Value, signed_first: bool) -> Value {
        let (left, right) = (self.widened(left, &Type::I64), self.widened(right, &Type::I64));
        let zero = self.int(Type::I64, 0);
        let negative = self.compare(IntCond::Slt, if signed_first { left } else { right }, zero);
        let below = matches!(op, BinaryOp::Lt | BinaryOp::LtEq);
        let above = matches!(op, BinaryOp::Gt | BinaryOp::GtEq);
        let holds = if signed_first { below } else { above };
        let condition = conditions(op).map_or(IntCond::Eq, |(_, _, without)| without);
        self.either(negative, &Type::I1, |f| f.boolean(holds), |f| f.compare(condition, left, right))
    }

    /// `long op number`, where `long` has 64 bits: with the whole part of the number, and with its fraction when both
    /// are equal.
    fn compare_long(&mut self, op: BinaryOp, long: Value, number: Value, native: Native) -> Option<Value> {
        let (float, with_sign, without) = conditions(op)?;
        let unsigned = is_unsigned(native);
        let (least, past) = if unsigned { (0.0, PAST_UNSIGNED) } else { (-PAST_SIGNED, PAST_SIGNED) };
        let (least, past) = (self.number(least), self.number(past));
        let (from, to) = (self.float(FloatCond::Ge, number, least), self.float(FloatCond::Lt, number, past));
        let inside = self.binary(Bin::Band, from, to, Type::I1);
        let compared = |f: &mut Self| {
            let whole = f.body.emit(Op::Unary { op: Un::Fwhole, arg: number }, Type::F64);
            let to_int = if unsigned { ConvertOp::Ftoui } else { ConvertOp::Ftosi };
            let int = f.convert_op(to_int, whole, Type::I64);
            let same = f.compare(IntCond::Eq, long, int);
            let rest = f.float(float, whole, number);
            let tie = f.binary(Bin::Band, same, rest, Type::I1);
            let strict = match if unsigned { without } else { with_sign } {
                IntCond::Eq => return tie,
                IntCond::Sle => IntCond::Slt,
                IntCond::Ule => IntCond::Ult,
                IntCond::Sge => IntCond::Sgt,
                IntCond::Uge => IntCond::Ugt,
                strict => strict,
            };
            let apart = f.compare(strict, long, int);
            f.binary(Bin::Bor, apart, tie, Type::I1)
        };
        // Outside the range, and for a NaN, 0 compares as any value of the type does.
        Some(self.either(inside, &Type::I1, compared, |f| {
            let zero = f.number(0.0);
            f.float(float, zero, number)
        }))
    }
}

/// Whether a number of type `from` may be given where one of type `to` is kept.
pub(crate) fn may_widen(from: &Type, to: &Type) -> bool {
    match from {
        Type::I8 | Type::F64 => is_number(to),
        Type::I32 => matches!(to, Type::I64 | Type::F64),
        Type::F32 => *to == Type::F64,
        _ => false,
    }
}
