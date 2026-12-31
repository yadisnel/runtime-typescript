//! The native numeric types in a program: the literals written where one is expected, the
//! conversions rt makes on its own, and the operators.

use rtc_swc::ast::{BinExpr, BinaryOp, Expr, UnaryOp};
use rtc_swc::common::{Span, Spanned};

use crate::arithmetic::{Operand, Operation};
use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};
use crate::numeric::{Literal, Misfit, Native, Outcome, literal_of, operate};

/// `num::literal-range`: a literal out of the range of its type.
pub const LITERAL_RANGE: &str = "num::literal-range";
/// `num::literal-fraction`: a literal with a fraction where an integer is expected.
pub const LITERAL_FRACTION: &str = "num::literal-fraction";
/// `num::implicit-narrowing`: a conversion that may lose values and is not written.
pub const IMPLICIT_NARROWING: &str = "num::implicit-narrowing";
/// `num::mixed-operands`: an operator between two types no type holds together.
pub const MIXED_OPERANDS: &str = "num::mixed-operands";
/// `num::bigint-mix`: an operator between a `bigint` and a number, the official TS2365.
pub const BIGINT_MIX: &str = "num::bigint-mix";

/// Which number an operand is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numeric {
    /// A `number`.
    Number,
    /// One of a native type.
    Native(Native),
}

impl Numeric {
    fn native(self) -> Option<Native> {
        match self {
            Self::Number => None,
            Self::Native(native) => Some(native),
        }
    }
}

/// Adds to `out` the literals that `expr` gives; whether it gives nothing else.
fn results(expr: &Expr, out: &mut Vec<Literal>) -> bool {
    match expr {
        Expr::Paren(paren) => results(&paren.expr, out),
        Expr::Cond(cond) => results(&cond.cons, out) && results(&cond.alt, out),
        _ => literal_of(expr).map(|literal| out.push(literal)).is_some(),
    }
}

impl Checker {
    /// The native type `ty` is.
    pub(crate) fn native(&self, ty: TypeId) -> Option<Native> {
        match self.types.get(ty) {
            Type::Native(native) => Some(*native),
            _ => None,
        }
    }

    /// The native type that the values of `ty` are of, with the refinements of an intersection left out: `i32` for
    /// `i32 & Min<1>`.
    fn native_held(&self, ty: TypeId) -> Option<(TypeId, Native)> {
        let parts = match self.types.get(ty) {
            Type::Intersection(parts) => parts.as_slice(),
            _ => &[ty],
        };
        parts.iter().find_map(|part| self.native(*part).map(|native| (*part, native)))
    }

    /// The type of the numeric literal `expr` where the context expects a native type: that type, which the literal
    /// must be a value of.
    pub(crate) fn native_literal(&mut self, expr: &Expr, expected: Option<TypeId>) -> Option<TypeId> {
        let expected = expected.filter(|_| self.types.has_native())?;
        let members = self.types.members(expected);
        if members.contains(&well_known::NUMBER) {
            return None;
        }
        let natives: Vec<(TypeId, Native)> = members.into_iter().filter_map(|m| self.native_held(m)).collect();
        let (first, native) = *natives.first()?;
        let literal = literal_of(expr)?;
        if let Some((ty, _)) = natives.iter().find(|(_, native)| native.takes_literal(literal).is_ok()) {
            return Some(*ty);
        }
        if let Err(misfit) = native.takes_literal(literal) {
            self.report_literal(misfit, native, expr.span());
        }
        Some(first)
    }

    fn report_literal(&mut self, misfit: Misfit, native: Native, at: Span) {
        let name = native.name();
        let (code, message) = match (misfit, native.range()) {
            (Misfit::Range, Some((least, most))) => {
                (LITERAL_RANGE, format!("the number is out of the range of '{name}', from {least} to {most}"))
            }
            _ => (LITERAL_FRACTION, format!("the number has a fraction, and '{name}' holds integers")),
        };
        self.report(code, at, message);
    }

    /// The type that `given` tells an inference beside the other `members` of an intersection: a literal of a number is
    /// one of the native type among them, which is the type that the value has there.
    pub(crate) fn written_as_native(&self, given: TypeId, members: &[TypeId]) -> TypeId {
        let is_literal = matches!(self.types.get(given), Type::NumberLiteral(_));
        members.iter().copied().find(|member| is_literal && self.native(*member).is_some()).unwrap_or(given)
    }

    /// What types the literals among the operands of an arithmetic operator: the native type its result is given to.
    /// `/` and `**` give a `number` whatever they take.
    pub(crate) fn operand_context(&self, op: BinaryOp, expected: Option<TypeId>) -> Option<TypeId> {
        use BinaryOp::{Add, BitAnd, BitOr, BitXor, LShift, Mod, Mul, RShift, Sub, ZeroFillRShift};
        let keeps = matches!(op, Add | Sub | Mul | Mod | BitAnd | BitOr | BitXor | LShift | RShift | ZeroFillRShift);
        expected.filter(|ty| keeps && self.native(*ty).is_some())
    }

    /// The operands of a binary operator, where a literal beside a native type is one of its values when it can be.
    pub(crate) fn beside_native(&mut self, binary: &BinExpr, left: TypeId, right: TypeId) -> (TypeId, TypeId) {
        if !self.types.has_native() || binary.op == BinaryOp::Exp {
            return (left, right);
        }
        (self.taken_beside(&binary.left, left, right), self.taken_beside(&binary.right, right, left))
    }

    /// The type of the operand or of the branch `expr`, of type `ty`, beside one of type `other`. The literals that a
    /// conditional gives are taken like one written in its place.
    pub(crate) fn taken_beside(&mut self, expr: &Expr, ty: TypeId, other: TypeId) -> TypeId {
        let mut given = Vec::new();
        if !results(expr, &mut given) {
            return ty;
        }
        let other = self.non_null(other);
        let Some(native) = self.numeric_operand(other).and_then(Numeric::native) else { return ty };
        if !given.iter().all(|literal| native.takes_literal(*literal).is_ok()) {
            return ty;
        }
        let taken = self.types.intern(Type::Native(native));
        self.record_taken(expr, taken);
        taken
    }

    /// Records `taken` as the type of `expr` and of what it gives.
    fn record_taken(&mut self, expr: &Expr, taken: TypeId) {
        self.ir.expression(self.file, expr, taken);
        match expr {
            Expr::Paren(paren) => self.record_taken(&paren.expr, taken),
            Expr::Cond(cond) => {
                self.record_taken(&cond.cons, taken);
                self.record_taken(&cond.alt, taken);
            }
            _ => {}
        }
    }

    /// Whether a value of `source` becomes one of `target` with the conversions rt makes on its own; `None` when
    /// neither is a native type.
    pub(crate) fn converts(&mut self, source: TypeId, target: TypeId) -> Option<bool> {
        if source == target || !self.types.has_native() {
            return None;
        }
        let (from, to) = (self.types.members(source), self.types.members(target));
        from.iter().chain(&to).any(|ty| self.native_held(*ty).is_some()).then_some(())?;
        Some(from.into_iter().all(|member| self.converts_to(member, target, &to)))
    }

    fn converts_to(&mut self, member: TypeId, target: TypeId, to: &[TypeId]) -> bool {
        let written = match self.types.get(member) {
            Type::EnumMember { value, .. } => *value,
            _ => member,
        };
        let written = self.native_held(written).map_or(written, |(held, _)| held);
        let natives = || to.iter().filter_map(|ty| self.native(*ty));
        let converts = match self.types.get(written) {
            Type::Native(native) => {
                natives().any(|to| native.widens_to(to))
                    || native.widens_to_number() && to.contains(&well_known::NUMBER)
            }
            Type::NumberLiteral(bits) => {
                let literal = Literal::of_number(f64::from_bits(*bits));
                natives().any(|to| to.takes_literal(literal).is_ok())
            }
            _ => false,
        };
        converts || self.relations.assignable(&mut self.types, member, target)
    }

    /// What a function expression without an annotation gives where its context expects `expected`: that type when what it
    /// returns becomes one of its values with the conversions that rt makes on its own, as it does with an annotation. The
    /// array that `() => []` gives is of the type expected too, since nothing else tells what it will have.
    pub(crate) fn returned_as(&mut self, returned: TypeId, expected: Option<TypeId>) -> TypeId {
        let Some(expected) = expected else { return returned };
        let is_empty = matches!(self.types.get(returned), Type::Array { element: well_known::NEVER, .. });
        let opened = self.types.expand(expected);
        let is_list = matches!(self.types.get(opened), Type::Array { .. });
        if is_empty && is_list && !self.types.mentions_param(opened) {
            return expected;
        }
        let fits = self.relations.assignable(&mut self.types, returned, expected);
        if !fits && self.converts(returned, expected) == Some(true) { expected } else { returned }
    }

    /// Reports a number given to a type that does not hold it: a literal, or a conversion that may lose values;
    /// whether it was one of those.
    pub(crate) fn report_narrowing(&mut self, source: TypeId, target: TypeId, at: Span) -> bool {
        if !self.types.has_native() {
            return false;
        }
        let from: Vec<TypeId> = self.types.members(source);
        let Some(misfit) = from.into_iter().find(|member| !self.assignable(*member, target)) else { return false };
        let to = self.types.members(target);
        let native = to.iter().find_map(|ty| self.native(*ty));
        let written = match self.types.get(misfit) {
            Type::EnumMember { value, .. } => *value,
            _ => self.native_held(misfit).map_or(misfit, |(held, _)| held),
        };
        let (source, wanted) = match (self.types.get(written).clone(), native) {
            (Type::NumberLiteral(bits), Some(native)) => {
                if let Err(misfit) = native.takes_literal(Literal::of_number(f64::from_bits(bits))) {
                    self.report_literal(misfit, native, at);
                }
                return true;
            }
            (Type::Number, Some(native)) => ("number", native.name()),
            (Type::Native(from), Some(native)) => (from.name(), native.name()),
            (Type::Native(from), None) if to.contains(&well_known::NUMBER) => (from.name(), "number"),
            _ => return false,
        };
        let message = format!("a value of type '{source}' may not be one of '{wanted}'");
        self.report(IMPLICIT_NARROWING, at, message);
        true
    }

    /// The type of `left op right` when one of them is a native type and both are numbers.
    pub(crate) fn operate_native(&mut self, operation: Operation, left: Operand, right: Operand) -> Option<TypeId> {
        if !self.types.has_native() {
            return None;
        }
        let [a, b] = [left.ty, right.ty].map(|ty| self.numeric_operand(ty));
        let (a, b) = (a?.native(), b?.native());
        if a.is_none() && b.is_none() {
            return None;
        }
        Some(match operate(operation.op, a, b) {
            Outcome::Native(native) => self.types.intern(Type::Native(native)),
            Outcome::Number => well_known::NUMBER,
            Outcome::Mixed => {
                let [a, b] = [a, b].map(|native| native.map_or("number", Native::name));
                self.report(MIXED_OPERANDS, operation.at, format!("no type holds the values of '{a}' and of '{b}'"));
                well_known::ERROR
            }
        })
    }

    /// Whether every value of type `ty` has one native type.
    pub(crate) fn is_native_number(&self, ty: TypeId) -> bool {
        self.numeric_operand(ty).and_then(Numeric::native).is_some()
    }

    /// Which number a value of type `ty` is, if it is one.
    fn numeric_operand(&self, ty: TypeId) -> Option<Numeric> {
        match self.types.get(ty) {
            Type::Native(native) => Some(Numeric::Native(*native)),
            Type::Number | Type::NumberLiteral(_) => Some(Numeric::Number),
            Type::EnumMember { value, .. } if *value != ty => self.numeric_operand(*value),
            Type::Intersection(_) => self.native_held(ty).map(|(_, native)| Numeric::Native(native)),
            Type::Param(param) => {
                self.types.constraint(*param).filter(|c| *c != ty).and_then(|c| self.numeric_operand(c))
            }
            Type::Union(members) => {
                let number = |m: &TypeId| self.numeric_operand(*m) == Some(Numeric::Number);
                members.iter().all(number).then_some(Numeric::Number)
            }
            _ => None,
        }
    }

    /// What `-`, `+`, `~`, `++` and `--` give for a native operand: its type, a `number` for `~` of a float.
    pub(crate) fn native_unary(&self, op: Option<UnaryOp>, operand: TypeId) -> Option<TypeId> {
        let native = self.native(operand)?;
        Some(if op == Some(UnaryOp::Tilde) && !native.is_integer() { well_known::NUMBER } else { operand })
    }

    /// The type of an index: a native number reads the positions a `number` does.
    pub(crate) fn as_index(&self, index: TypeId) -> TypeId {
        if self.native(index).is_some() { well_known::NUMBER } else { index }
    }

    /// Whether both types are numbers and one is native: they are compared by their exact values.
    pub(crate) fn compares_natives(&self, left: TypeId, right: TypeId) -> bool {
        let numbers = [left, right].map(|ty| self.numeric_operand(ty));
        numbers.iter().all(Option::is_some) && numbers.iter().flatten().any(|number| number.native().is_some())
    }

    /// Gives the names of the environment `i32`, `i64`, `u8`, `u32`, `u64` and `f32` their native types: for the
    /// official compiler they are aliases of `number`.
    pub(crate) fn declare_natives(&mut self) {
        for native in Native::ALL {
            if self.declares_type(native.name(), well_known::NUMBER) {
                let ty = self.types.intern(Type::Native(native));
                self.declare_type(native.name(), ty);
            }
        }
    }
}
