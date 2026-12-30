//! The operators on the native numbers (004) as JavaScript that gives the same (009 FR-017). An integer of up to 32 bits is
//! a `number` and one of 64 bits a `bigint`. What does not fit throws in a development build and keeps its low bits in a
//! release one, as on the server.

use rtc_swc::ast::{AssignTarget, BinaryOp, Expr, Lit, MemberExpr, MemberProp, SimpleAssignTarget, UnaryOp, UpdateOp};
use rtc_types::numeric::{Native, Outcome, operate};

use crate::facts::{Constant, Numeric, Operands};
use crate::tree;

/// How many bits an integer has.
const LONG: f64 = 64.0;
/// The names of the object and of the key of a place that is read and written, in the function that has them.
const OBJECT: &str = "@object";
const KEY: &str = "@key";
/// Up to here every whole number is an `f32`.
const WHOLE_SINGLE: f64 = 16_777_216.0;

/// Writes the operators of a build.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Numbers {
    /// Whether what does not fit keeps its low bits instead of throwing.
    pub is_release: bool,
}

fn native(numeric: Option<Numeric>) -> Option<Native> {
    match numeric {
        Some(Numeric::Native(native)) => Some(native),
        _ => None,
    }
}

fn is_long(native: Native) -> bool {
    Numeric::Native(native).is_long()
}

/// The literal of a native type as the browser has it.
pub(crate) fn constant(value: Constant) -> Expr {
    match value {
        Constant::Long(value) => tree::long(value),
        Constant::Single(value) if value.fract() == 0.0 && value.abs() <= WHOLE_SINGLE => signed(value),
        Constant::Single(value) => rounded(signed(value)),
    }
}

fn signed(value: f64) -> Expr {
    let number = tree::number(value.abs());
    if value.is_sign_negative() { tree::unary(UnaryOp::Minus, number) } else { number }
}

fn rounded(value: Expr) -> Expr {
    tree::global("Math", "fround", vec![value])
}

/// `value`, a number of up to 64 bits, as an integer of 64 bits. `is_sure` says that it is a number.
pub(crate) fn widened(value: Expr, is_sure: bool) -> Expr {
    if let Expr::Lit(Lit::Num(number)) = &value
        && let rtc_types::numeric::Literal::Integer(whole) = rtc_types::numeric::Literal::of_number(number.value)
    {
        return tree::long(whole);
    }
    if is_sure { tree::call(tree::name("BigInt"), vec![value]) } else { tree::runtime("long", vec![value]) }
}

/// `value` as an operand of an operator on integers of 64 bits.
fn as_long(value: Expr, of: Option<Numeric>) -> Expr {
    if of.is_some_and(Numeric::is_long) { value } else { widened(value, true) }
}

/// `value` as an operand of an operator on `number`.
fn as_number(value: Expr, of: Option<Numeric>) -> Expr {
    if of.is_some_and(Numeric::is_long) { tree::call(tree::name("Number"), vec![value]) } else { value }
}

impl Numbers {
    /// `value`, the result of an operation, as a value of the type `of`.
    fn kept(self, of: Native, value: Expr) -> Expr {
        if of == Native::F32 {
            return rounded(value);
        }
        if self.is_release {
            return cut(of, value);
        }
        let Some((least, most)) = of.range() else { return value };
        // The ends of the ranges of up to 32 bits are numbers that every double has.
        let end = |end: i128| if is_long(of) { tree::long(end) } else { small(end) };
        tree::runtime("fits", vec![value, end(least), end(most)])
    }

    /// `left op right`, or nothing when it is the operator of JavaScript.
    pub fn binary(self, op: BinaryOp, operands: Operands, left: Expr, right: Expr) -> Result<Expr, Box<[Expr; 2]>> {
        let (Some(_), Some(_)) = (operands.left, operands.right) else { return Err(Box::new([left, right])) };
        let (a, b) = (native(operands.left), native(operands.right));
        if (a, b) == (None, None) || is_comparison(op) {
            return Err(Box::new([left, right]));
        }
        match operate(op, a, b) {
            Outcome::Native(Native::F32) => Ok(rounded(tree::binary(op, left, right))),
            Outcome::Native(of) => Ok(self.integer(op, of, operands, [left, right])),
            Outcome::Number | Outcome::Mixed => {
                Err(Box::new([as_number(left, operands.left), as_number(right, operands.right)]))
            }
        }
    }

    fn integer(self, op: BinaryOp, of: Native, operands: Operands, [left, right]: [Expr; 2]) -> Expr {
        if matches!(op, BinaryOp::LShift | BinaryOp::RShift | BinaryOp::ZeroFillRShift) {
            return shifted(op, of, left, (right, operands.right));
        }
        let (left, right) =
            if is_long(of) { (as_long(left, operands.left), as_long(right, operands.right)) } else { (left, right) };
        match op {
            BinaryOp::Mod => tree::runtime("rest", vec![left, right]),
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor => {
                let bits = tree::binary(op, left, right);
                if of == Native::U32 { cut(of, bits) } else { bits }
            }
            // The product of two integers of 32 bits has more bits than a `number` holds.
            BinaryOp::Mul if self.is_release && matches!(of, Native::I32 | Native::U32) => {
                let low = tree::global("Math", "imul", vec![left, right]);
                if of == Native::U32 { cut(of, low) } else { low }
            }
            _ => self.kept(of, tree::binary(op, left, right)),
        }
    }

    /// `-value`, `+value` or `~value` of a native number, or nothing when it is the operator of JavaScript.
    pub fn unary(self, op: UnaryOp, operand: Option<Numeric>, value: Expr) -> Result<Expr, Expr> {
        let Some(of) = native(operand) else { return Err(value) };
        match op {
            UnaryOp::Plus => Ok(value),
            UnaryOp::Minus if of == Native::F32 => Err(value),
            UnaryOp::Minus => Ok(self.kept(of, tree::unary(op, value))),
            UnaryOp::Tilde if matches!(of, Native::U8 | Native::U32 | Native::U64) => {
                Ok(cut(of, tree::unary(op, value)))
            }
            _ => Err(value),
        }
    }

    /// `target op= right` of native numbers, or nothing when it is the operator of JavaScript.
    pub fn compound(
        self,
        op: BinaryOp,
        operands: Operands,
        target: AssignTarget,
        right: Expr,
    ) -> Result<Expr, Box<(AssignTarget, Expr)>> {
        let has_native = native(operands.left).is_some() || native(operands.right).is_some_and(is_long);
        if !has_native || operands.right.is_none() {
            return Err(Box::new((target, right)));
        }
        Ok(in_place(target, |read, write| {
            let value = self.binary(op, operands, read, right).unwrap_or_else(|parts| {
                let [a, b] = *parts;
                tree::binary(op, a, b)
            });
            tree::assign(write, value)
        }))
    }

    /// `++target`, `target++` and the like of a native number. `is_used` says that something reads its value.
    pub fn update(self, op: UpdateOp, of: Native, target: AssignTarget, is_old: bool) -> Expr {
        let one = || if is_long(of) { tree::long(1) } else { tree::number(1.0) };
        let (there, back) = match op {
            UpdateOp::PlusPlus => (BinaryOp::Add, BinaryOp::Sub),
            UpdateOp::MinusMinus => (BinaryOp::Sub, BinaryOp::Add),
        };
        in_place(target, |read, write| {
            let changed = tree::assign(write, self.kept(of, tree::binary(there, read, one())));
            if !is_old {
                return changed;
            }
            // The value before: the other operator undoes this one, also when only the low bits are left.
            let undone = tree::binary(back, changed, one());
            if self.is_release { cut(of, undone) } else { undone }
        })
    }
}

/// An end of the range of an integer of up to 32 bits.
fn small(end: i128) -> Expr {
    let magnitude = u32::try_from(end.unsigned_abs()).unwrap_or(u32::MAX);
    signed(if end < 0 { -f64::from(magnitude) } else { f64::from(magnitude) })
}

/// The low bits of `value`, as a value of the type `of`.
fn cut(of: Native, value: Expr) -> Expr {
    let long = |function: &str, value| tree::global("BigInt", function, vec![tree::number(LONG), value]);
    match of {
        Native::I32 => tree::binary(BinaryOp::BitOr, value, tree::number(0.0)),
        Native::U32 => tree::binary(BinaryOp::ZeroFillRShift, value, tree::number(0.0)),
        Native::U8 => tree::binary(BinaryOp::BitAnd, value, tree::number(255.0)),
        Native::I64 => long("asIntN", value),
        Native::U64 => long("asUintN", value),
        Native::F32 => rounded(value),
    }
}

/// A shift. The bits to shift by are taken modulo the width, which JavaScript does only for 32 bits.
fn shifted(op: BinaryOp, of: Native, left: Expr, (right, by): (Expr, Option<Numeric>)) -> Expr {
    let small_count = |right: Expr| {
        if by.is_some_and(Numeric::is_long) {
            cut(
                Native::I32,
                tree::call(tree::name("Number"), vec![tree::binary(BinaryOp::BitAnd, right, tree::long(63))]),
            )
        } else {
            right
        }
    };
    // `>>` of a type without sign brings zeros.
    let zeros = if op == BinaryOp::RShift { BinaryOp::ZeroFillRShift } else { op };
    match of {
        Native::I32 if op == BinaryOp::ZeroFillRShift => cut(of, tree::binary(op, left, small_count(right))),
        Native::U32 => {
            let value = tree::binary(zeros, left, small_count(right));
            if op == BinaryOp::LShift { cut(of, value) } else { value }
        }
        Native::U8 => {
            let count = tree::binary(BinaryOp::BitAnd, small_count(right), tree::number(7.0));
            let value = tree::binary(zeros, left, count);
            if op == BinaryOp::LShift { cut(of, value) } else { value }
        }
        Native::I64 | Native::U64 => {
            let count = long_count(right, by);
            match (op, of) {
                (BinaryOp::LShift, _) => cut(of, tree::binary(op, left, count)),
                (BinaryOp::ZeroFillRShift, Native::I64) => {
                    cut(of, tree::binary(BinaryOp::RShift, cut(Native::U64, left), count))
                }
                _ => tree::binary(BinaryOp::RShift, left, count),
            }
        }
        Native::I32 | Native::F32 => tree::binary(op, left, small_count(right)),
    }
}

/// How many bits a value of 64 bits is shifted by.
fn long_count(count: Expr, of: Option<Numeric>) -> Expr {
    if of.is_some_and(Numeric::is_long) {
        return tree::binary(BinaryOp::BitAnd, count, tree::long(63));
    }
    if let Expr::Lit(Lit::Num(number)) = &count
        && (0.0..LONG).contains(&number.value)
    {
        return widened(count, true);
    }
    widened(tree::binary(BinaryOp::BitAnd, count, tree::number(63.0)), true)
}

fn is_comparison(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Lt
            | BinaryOp::LtEq
            | BinaryOp::Gt
            | BinaryOp::GtEq
            | BinaryOp::EqEq
            | BinaryOp::NotEq
            | BinaryOp::EqEqEq
            | BinaryOp::NotEqEq
            | BinaryOp::In
            | BinaryOp::InstanceOf
            | BinaryOp::LogicalAnd
            | BinaryOp::LogicalOr
            | BinaryOp::NullishCoalescing
    )
}

/// What `change` makes of a place, which it reads and writes. The parts of the place run once.
fn in_place(target: AssignTarget, change: impl FnOnce(Expr, AssignTarget) -> Expr) -> Expr {
    let member = match target {
        AssignTarget::Simple(SimpleAssignTarget::Member(member)) => member,
        AssignTarget::Simple(SimpleAssignTarget::Ident(name)) => {
            let read = Expr::Ident(name.id.clone());
            return change(read, AssignTarget::Simple(SimpleAssignTarget::Ident(name)));
        }
        // No other place holds a native number.
        target => return change(tree::name("undefined"), target),
    };
    if is_plain(&member.obj) && !matches!(&member.prop, MemberProp::Computed(key) if !is_plain(&key.expr)) {
        return change(Expr::Member(member.clone()), AssignTarget::Simple(SimpleAssignTarget::Member(member)));
    }
    let MemberExpr { span, obj, prop } = member;
    let (mut names, mut values) = (vec![OBJECT], vec![*obj]);
    let prop = match prop {
        MemberProp::Computed(mut key) => {
            values.push(std::mem::replace(&mut *key.expr, tree::name(KEY)));
            names.push(KEY);
            MemberProp::Computed(key)
        }
        prop => prop,
    };
    let member = MemberExpr { span, obj: Box::new(tree::name(OBJECT)), prop };
    let changed = change(Expr::Member(member.clone()), AssignTarget::Simple(SimpleAssignTarget::Member(member)));
    tree::call(tree::giving(&names, changed), values)
}

/// Whether reading `expr` twice is as reading it once.
fn is_plain(expr: &Expr) -> bool {
    matches!(expr, Expr::Ident(_) | Expr::This(_) | Expr::Lit(_))
}
