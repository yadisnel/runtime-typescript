//! Operators on values: arithmetic, bitwise operators, comparisons and `typeof`.

use rtc_ir::inst::{BinaryOp as Bin, ConvertOp, FloatCond, IntCond, UnaryOp as Un};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{BinExpr, BinaryOp, Expr, Lit, UnaryExpr, UnaryOp};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;
use crate::integers::is_number;
use crate::primitives::Hint;
use crate::ssa::index;
use crate::types::is_unit;

/// The operators of `rt_bigint_binary`, by its number for each (`contracts/api-rt-abi.md`).
const BIGINT_OPERATORS: [BinaryOp; 11] = [
    BinaryOp::Add,
    BinaryOp::Sub,
    BinaryOp::Mul,
    BinaryOp::Div,
    BinaryOp::Mod,
    BinaryOp::Exp,
    BinaryOp::BitAnd,
    BinaryOp::BitOr,
    BinaryOp::BitXor,
    BinaryOp::LShift,
    BinaryOp::RShift,
];

/// What `typeof` gives for a function.
pub(crate) const FUNCTION: &str = "function";

/// What `typeof` gives for a value of type `ty`.
pub(crate) fn type_name(ty: &Type) -> &'static str {
    match ty {
        Type::I1 => "boolean",
        ty if is_number(ty) => "number",
        Type::Str => "string",
        Type::BigInt => "bigint",
        Type::Symbol => "symbol",
        Type::Undefined => "undefined",
        Type::Closure(_) => FUNCTION,
        _ => "object",
    }
}

impl FunctionCx<'_, '_> {
    pub fn unary(&mut self, unary: &UnaryExpr) -> Lower<Value> {
        if unary.op == UnaryOp::TypeOf && self.is_declared_function(&unary.arg) {
            return Ok(self.string(FUNCTION));
        }
        if unary.op == UnaryOp::TypeOf
            && let Some(name) = self.type_name_of_method(&unary.arg)?
        {
            return Ok(name);
        }
        let mut value = self.expr(&unary.arg)?;
        if matches!(unary.op, UnaryOp::Minus | UnaryOp::Tilde) && self.may_be_object(value) {
            let types = [self.checked(&unary.arg)?];
            value = self.number_of(value, &types, unary.span)?;
        }
        if let Some(value) = self.native_unary(unary.op, value, unary.span)? {
            return Ok(value);
        }
        match unary.op {
            UnaryOp::Bang => {
                let truth = self.truthy(value, unary.span)?;
                Ok(self.not(truth))
            }
            UnaryOp::TypeOf => self.type_of(value),
            UnaryOp::Plus => {
                let types = [self.checked(&unary.arg)?];
                self.number_of(value, &types, unary.span)
            }
            _ => self.signed(unary.op, value, unary.span),
        }
    }

    /// `-value` or `~value`: of a union, the one of the member it holds.
    fn signed(&mut self, op: UnaryOp, value: Value, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) if self.may_be_big(value) => {
                let out = self.cx.union(&[Type::F64, Type::BigInt]);
                self.per_member(value, &out, |f, inner, _| {
                    let signed = f.signed(op, inner, span)?;
                    f.convert(signed, &out, span).map(Some)
                })
            }
            Type::F64 if op == UnaryOp::Minus => Ok(self.body.emit(Op::Unary { op: Un::Fneg, arg: value }, Type::F64)),
            Type::BigInt => {
                let op = self.int(Type::I32, i64::from(op == UnaryOp::Tilde));
                let (bits, region) = (self.int(Type::I64, 0), self.int(Type::I8, REGION_HEAP));
                Ok(self.call_runtime("rt_bigint_unary", vec![op, bits, value, region]))
            }
            Type::F32 | Type::F64 if op == UnaryOp::Tilde => {
                let value = self.as_float(value);
                let int = self.int32_of(value);
                let not = self.body.emit(Op::Unary { op: Un::Bnot, arg: int }, Type::I32);
                Ok(self.body.emit(Op::Convert { op: ConvertOp::Sitof, ty: Type::F64, arg: not }, Type::F64))
            }
            _ => self.fail(span, format!("`{}` on this value", op.as_str())),
        }
    }

    /// Whether `value` is a union that may hold a `bigint`.
    pub fn may_be_big(&self, value: Value) -> bool {
        let ty = self.ty(value);
        matches!(ty, Type::Union(_)) && self.cx.members(&ty).contains(&Type::BigInt)
    }

    /// `typeof value`.
    pub fn type_of(&mut self, value: Value) -> Lower<Value> {
        match self.ty(value) {
            Type::Union(_) => self.per_member(value, &Type::Str, |f, inner, _| f.type_of(inner).map(Some)),
            ty if self.cx.is_view(&ty) => {
                let whole = self.seen_through(value);
                self.type_of(whole)
            }
            ty => Ok(self.string(type_name(&ty))),
        }
    }

    /// Whether `typeof value` is `name`.
    fn is_named(&mut self, value: Value, name: &str) -> Lower<Value> {
        let ty = self.ty(value);
        if self.cx.is_view(&ty) {
            let whole = self.seen_through(value);
            return self.is_named(whole, name);
        }
        if self.cx.members(&ty).iter().any(|member| self.cx.is_view(member)) {
            return self.per_member(value, &Type::I1, |f, inner, _| f.is_named(inner, name).map(Some));
        }
        Ok(self.holds(value, |member| name == type_name(member)))
    }

    /// Whether `value` is an object, or a union that may hold one.
    fn may_be_object(&self, value: Value) -> bool {
        self.cx.members(&self.ty(value)).iter().any(Type::is_object)
    }

    /// The `ToNumber` of ECMAScript of `value`, of one of the types `types` when it is an object.
    pub fn number_of(&mut self, value: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        match self.ty(value) {
            ty if is_number(&ty) => Ok(self.as_float(value)),
            Type::Str => Ok(self.call_runtime("rt_string_to_number", vec![value])),
            Type::I1 => {
                let int = self.body.emit(Op::Convert { op: ConvertOp::Uext, ty: Type::I32, arg: value }, Type::I32);
                Ok(self.body.emit(Op::Convert { op: ConvertOp::Sitof, ty: Type::F64, arg: int }, Type::F64))
            }
            Type::BigInt => Ok(self.call_runtime("rt_bigint_to_number", vec![value])),
            Type::Symbol => Ok(self.never_converted(true, Type::F64)),
            Type::Null => Ok(self.number(0.0)),
            Type::Undefined => Ok(self.number(f64::NAN)),
            Type::Union(_) => {
                self.per_member(value, &Type::F64, |f, inner, _| f.number_of(inner, types, span).map(Some))
            }
            Type::Struct(shape) if !self.is_tuple(shape) => self.number_of_object(value, types, span),
            Type::Ptr => self.number_of_object(value, types, span),
            Type::Array(_) | Type::Struct(_) | Type::Closure(_) => {
                let text = self.text_of(value, types, REGION_HEAP, span)?;
                self.number_of(text, &[], span)
            }
            ty => self.fail(span, format!("the number of a value of type {ty}")),
        }
    }

    fn number_of_object(&mut self, object: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        let number = |f: &mut FunctionCx<'_, '_>, value| f.number_of(value, &[], span);
        self.with_primitive(object, (types, Hint::Number), (&Type::F64, span), &number)
    }

    pub fn int32_of(&mut self, value: Value) -> Value {
        self.body.emit(Op::Convert { op: ConvertOp::ToInt, ty: Type::I32, arg: value }, Type::I32)
    }

    /// The result of a binary operator that evaluates both sides, whose values have the types `types`.
    pub fn operator(
        &mut self,
        op: BinaryOp,
        [left, right]: [Value; 2],
        types: [TypeId; 2],
        span: Span,
    ) -> Lower<Value> {
        if let Some(value) = self.native_operator(op, left, right, span)? {
            return Ok(value);
        }
        let [left, right] = self.beside_bigint([left, right]);
        match op {
            BinaryOp::EqEqEq => return self.strict_equal(left, right, span),
            BinaryOp::NotEqEq => {
                let equal = self.strict_equal(left, right, span)?;
                return Ok(self.not(equal));
            }
            BinaryOp::EqEq => return self.loose_equal(left, right, span),
            BinaryOp::NotEq => {
                let equal = self.loose_equal(left, right, span)?;
                return Ok(self.not(equal));
            }
            _ => {}
        }
        if let Some(value) = self.order_of_unions(op, [left, right], types, span)? {
            return Ok(value);
        }
        if let Some(value) = self.order_of_objects(op, [left, right], types, span)? {
            return Ok(value);
        }
        match (self.ty(left), self.ty(right)) {
            (Type::F64, Type::F64) => self.numeric(op, left, right, span),
            (Type::Str, _) | (_, Type::Str) if op == BinaryOp::Add => self.concat([left, right], types, span),
            (Type::Str, Type::Str) => {
                let Some((_, cond)) = order(op) else { return self.no_operator(op, span) };
                let sign = self.binary(Bin::Strcmp, left, right, Type::I32);
                let zero = self.int(Type::I32, 0);
                Ok(self.body.emit(Op::Icmp { cond, args: [sign, zero] }, Type::I1))
            }
            (Type::BigInt, Type::BigInt) => self.of_bigints(op, left, right, span),
            (Type::BigInt, _) if order(op).is_some() => self.beside(op, [left, right], true, span),
            (_, Type::BigInt) if order(op).is_some() => self.beside(op, [right, left], false, span),
            // The primitives of two objects of different kinds are compared as numbers.
            _ if order(op).is_some() => {
                let (left, right) = (self.number_of(left, &[], span)?, self.number_of(right, &[], span)?);
                self.numeric(op, left, right, span)
            }
            _ => self.no_operator(op, span),
        }
    }

    /// The order `op` of the `bigint` `big` and a primitive of another type, by their mathematical values. A `NaN` and a
    /// text that is no integer are in no order. `is_first` says whether `big` is on the left.
    fn beside(&mut self, op: BinaryOp, [big, other]: [Value; 2], is_first: bool, span: Span) -> Lower<Value> {
        let Some((cond, _)) = order(op) else { return self.no_operator(op, span) };
        let sign = if self.ty(other) == Type::Str {
            self.call_runtime("rt_bigint_compare_string", vec![big, other])
        } else {
            let number = self.number_of(other, &[], span)?;
            self.call_runtime("rt_bigint_compare_number", vec![big, number])
        };
        let zero = self.number(0.0);
        Ok(if is_first { self.float(cond, sign, zero) } else { self.float(cond, zero, sign) })
    }

    /// `left op right`, an order, when one side is an object: that of its primitive, the one of `left` read first.
    fn order_of_objects(
        &mut self,
        op: BinaryOp,
        [left, right]: [Value; 2],
        types: [TypeId; 2],
        span: Span,
    ) -> Lower<Option<Value>> {
        if order(op).is_none() {
            return Ok(None);
        }
        if self.ty(left).is_object() {
            return self
                .with_primitive(left, (&types[..1], Hint::Number), (&Type::I1, span), &|f, left| {
                    f.order_of_primitive(op, [left, right], types, span)
                })
                .map(Some);
        }
        if self.ty(right).is_object() {
            return self
                .with_primitive(right, (&types[1..], Hint::Number), (&Type::I1, span), &|f, right| {
                    f.order_of_primitive(op, [left, right], types, span)
                })
                .map(Some);
        }
        Ok(None)
    }

    /// The same once one side is a primitive, which may be of several types.
    fn order_of_primitive(
        &mut self,
        op: BinaryOp,
        [left, right]: [Value; 2],
        types: [TypeId; 2],
        span: Span,
    ) -> Lower<Value> {
        if matches!(self.ty(left), Type::Union(_)) {
            return self.per_member(left, &Type::I1, |f, left, _| {
                f.order_of_primitive(op, [left, right], types, span).map(Some)
            });
        }
        if matches!(self.ty(right), Type::Union(_)) {
            return self.per_member(right, &Type::I1, |f, right, _| {
                f.order_of_primitive(op, [left, right], types, span).map(Some)
            });
        }
        self.operator(op, [left, right], types, span)
    }

    /// `left op right`, an order, when one side is a union whose members are not all compared as the same numbers: that of
    /// the value it holds.
    fn order_of_unions(
        &mut self,
        op: BinaryOp,
        [left, right]: [Value; 2],
        types: [TypeId; 2],
        span: Span,
    ) -> Lower<Option<Value>> {
        if order(op).is_none() {
            return Ok(None);
        }
        let may_be_text = |f: &Self, value: Value| f.cx.members(&f.ty(value)).contains(&Type::Str);
        let has_texts = may_be_text(self, left) && may_be_text(self, right);
        let is_split = |f: &Self, value: Value| {
            let ty = f.ty(value);
            let members = f.cx.members(&ty);
            let asks =
                |member: &Type| *member == Type::BigInt || member.is_object() || has_texts && *member == Type::Str;
            matches!(ty, Type::Union(_)) && (members.iter().all(is_number) || members.iter().any(asks))
        };
        if is_split(self, left) {
            let each = |f: &mut Self, inner, _: &Type| f.operator(op, [inner, right], types, span).map(Some);
            return self.per_member(left, &Type::I1, each).map(Some);
        }
        if is_split(self, right) {
            let each = |f: &mut Self, inner, _: &Type| f.operator(op, [left, inner], types, span).map(Some);
            return self.per_member(right, &Type::I1, each).map(Some);
        }
        Ok(None)
    }

    /// A binary operator on two `bigint` values.
    fn of_bigints(&mut self, op: BinaryOp, left: Value, right: Value, span: Span) -> Lower<Value> {
        if let Some((_, cond)) = order(op) {
            let (order, zero) = (self.call_runtime("rt_bigint_compare", vec![left, right]), self.int(Type::I32, 0));
            return Ok(self.compare(cond, order, zero));
        }
        let Some(number) = BIGINT_OPERATORS.iter().position(|own| *own == op) else {
            return self.no_operator(op, span);
        };
        let (number, region) = (self.int(Type::I32, i64::from(index(number))), self.int(Type::I8, REGION_HEAP));
        Ok(self.call_runtime("rt_bigint_binary", vec![number, left, right, region]))
    }

    fn no_operator<T>(&self, op: BinaryOp, span: Span) -> Lower<T> {
        self.fail(span, format!("`{}` on these values", op.as_str()))
    }

    /// An operator on two values of type `number`.
    pub fn numeric(&mut self, op: BinaryOp, left: Value, right: Value, span: Span) -> Lower<Value> {
        if let Some((cond, whole)) = order(op) {
            if let Some([left, right]) = self.both_whole(left, right) {
                return Ok(self.compare(whole, left, right));
            }
            return Ok(self.float(cond, left, right));
        }
        let float = match op {
            BinaryOp::Add => Bin::Fadd,
            BinaryOp::Sub => Bin::Fsub,
            BinaryOp::Mul => Bin::Fmul,
            BinaryOp::Div => Bin::Fdiv,
            BinaryOp::Mod => Bin::Frem,
            BinaryOp::Exp => Bin::Fpow,
            op => return self.bitwise(op, left, right, span),
        };
        Ok(self.binary(float, left, right, Type::F64))
    }

    /// A bitwise operator on two numbers: on their `ToInt32`, with a signed result except for `>>>`.
    fn bitwise(&mut self, op: BinaryOp, left: Value, right: Value, span: Span) -> Lower<Value> {
        let int = match op {
            BinaryOp::BitAnd => Bin::Band,
            BinaryOp::BitOr => Bin::Bor,
            BinaryOp::BitXor => Bin::Bxor,
            BinaryOp::LShift => Bin::Ishl,
            BinaryOp::RShift => Bin::Sshr,
            BinaryOp::ZeroFillRShift => Bin::Ushr,
            op => return self.no_operator(op, span),
        };
        let (left, right) = (self.int32_of(left), self.int32_of(right));
        let out = self.binary(int, left, right, Type::I32);
        let back = if op == BinaryOp::ZeroFillRShift { ConvertOp::Uitof } else { ConvertOp::Sitof };
        Ok(self.body.emit(Op::Convert { op: back, ty: Type::F64, arg: out }, Type::F64))
    }

    /// `left === right`.
    pub fn strict_equal(&mut self, left: Value, right: Value, span: Span) -> Lower<Value> {
        if let Some(equal) = self.native_operator(BinaryOp::EqEqEq, left, right, span)? {
            return Ok(equal);
        }
        let (left_type, right_type) = (self.ty(left), self.ty(right));
        match (&left_type, &right_type) {
            (Type::Union(_), other) if is_unit(other) => Ok(self.holds(left, |m| m == other)),
            (other, Type::Union(_)) if is_unit(other) => Ok(self.holds(right, |m| m == other)),
            (Type::Union(_), _) => {
                self.per_member(left, &Type::I1, |f, inner, _| f.strict_equal(inner, right, span).map(Some))
            }
            (_, Type::Union(_)) => {
                self.per_member(right, &Type::I1, |f, inner, _| f.strict_equal(left, inner, span).map(Some))
            }
            (a, b) if self.cx.is_view(a) || self.cx.is_view(b) => {
                let left = if a.is_object() { self.seen_through(left) } else { left };
                let right = if b.is_object() { self.seen_through(right) } else { right };
                self.strict_equal(left, right, span)
            }
            (a, b) if (a.is_object() && b.is_object()) || (*a == Type::Symbol && a == b) => {
                let (left, right) = (self.cast(left, &Type::Ptr), self.cast(right, &Type::Ptr));
                Ok(self.compare(IntCond::Eq, left, right))
            }
            (Type::Closure(_), Type::Closure(_)) => self.same_function(left, right, span),
            (a, b) if a != b => Ok(self.boolean(false)),
            (Type::F64, _) => Ok(match self.both_whole(left, right) {
                Some([left, right]) => self.compare(IntCond::Eq, left, right),
                None => self.float(FloatCond::Eq, left, right),
            }),
            (Type::I1, _) => Ok(self.body.emit(Op::Icmp { cond: IntCond::Eq, args: [left, right] }, Type::I1)),
            (Type::Str, _) => Ok(self.binary(Bin::Streq, left, right, Type::I1)),
            (Type::BigInt, _) => Ok(self.equal_bigints(left, right)),
            (Type::Null | Type::Undefined, _) => Ok(self.boolean(true)),
            (ty, _) => self.fail(span, format!("the equality of values of type {ty}")),
        }
    }

    /// Whether two `bigint` values are the same number.
    pub fn equal_bigints(&mut self, left: Value, right: Value) -> Value {
        let order = self.call_runtime("rt_bigint_compare", vec![left, right]);
        let zero = self.int(Type::I32, 0);
        self.compare(IntCond::Eq, order, zero)
    }

    /// `left == right`, where one side is `null` or `undefined`.
    fn loose_equal(&mut self, left: Value, right: Value, span: Span) -> Lower<Value> {
        if is_unit(self.body.type_of(right)) {
            return Ok(self.holds(left, is_unit));
        }
        if is_unit(self.body.type_of(left)) {
            return Ok(self.holds(right, is_unit));
        }
        self.fail(span, "`==` between values that are not `null` or `undefined`")
    }

    /// `typeof x === "name"` or `!==`, in either order: a test of the member the value holds.
    pub fn typeof_test(&mut self, bin: &BinExpr) -> Lower<Option<Value>> {
        let negated = match bin.op {
            BinaryOp::EqEqEq => false,
            BinaryOp::NotEqEq => true,
            _ => return Ok(None),
        };
        let (operand, name) = match (bare(&bin.left), bare(&bin.right)) {
            (Expr::Unary(unary), Expr::Lit(Lit::Str(name))) | (Expr::Lit(Lit::Str(name)), Expr::Unary(unary))
                if unary.op == UnaryOp::TypeOf =>
            {
                (&unary.arg, name)
            }
            _ => return Ok(None),
        };
        let name = name.value.as_str().unwrap_or_default();
        if self.is_declared_function(operand) {
            return Ok(Some(self.boolean((name == FUNCTION) != negated)));
        }
        let held = if let Some(given) = self.type_name_of_method(operand)? {
            let name = self.string(name);
            self.binary(Bin::Streq, given, name, Type::I1)
        } else {
            let value = self.expr(operand)?;
            self.is_named(value, name)?
        };
        Ok(Some(if negated { self.not(held) } else { held }))
    }

    /// Whether `expr` names a function that a module declares. A generic one has no code until a call or a type gives
    /// its type arguments, and `typeof` needs none.
    fn is_declared_function(&self, expr: &Expr) -> bool {
        self.cx.named(bare(expr)).is_some_and(|symbol| self.cx.is_function(symbol))
    }
}

/// The conditions of an order operator, on floats and on the sign of a comparison.
fn order(op: BinaryOp) -> Option<(FloatCond, IntCond)> {
    match op {
        BinaryOp::Lt => Some((FloatCond::Lt, IntCond::Slt)),
        BinaryOp::LtEq => Some((FloatCond::Le, IntCond::Sle)),
        BinaryOp::Gt => Some((FloatCond::Gt, IntCond::Sgt)),
        BinaryOp::GtEq => Some((FloatCond::Ge, IntCond::Sge)),
        _ => None,
    }
}
