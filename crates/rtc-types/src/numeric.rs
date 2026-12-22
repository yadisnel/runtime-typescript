//! The native numeric types (004 FR-001 to FR-005, FR-007): `i32`, `i64`, `u8`, `u32`, `u64` and `f32`, which the
//! declarations of the environment name as aliases of `number`; the literals each takes, the lossless widenings between
//! them, and what an operator gives.

use rtc_swc::ast::{BinaryOp, Expr, Lit, Number, UnaryExpr, UnaryOp};

/// A native numeric type other than `f64`, which is `number`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Native {
    /// A signed 32-bit integer.
    I32,
    /// A signed 64-bit integer.
    I64,
    /// An unsigned 8-bit integer.
    U8,
    /// An unsigned 32-bit integer.
    U32,
    /// An unsigned 64-bit integer.
    U64,
    /// A 32-bit float.
    F32,
}

/// Why a literal is no value of a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// It is out of the range of the type (`num::literal-range`).
    Range,
    /// It has a fraction, and the type is an integer (`num::literal-fraction`).
    Fraction,
}

/// What a binary operator gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A native type.
    Native(Native),
    /// `number`.
    Number,
    /// Nothing: no type holds the values of both operands (`num::mixed-operands`).
    Mixed,
}

impl Native {
    /// Every native type, in the order of the contract.
    pub const ALL: [Self; 6] = [Self::I32, Self::I64, Self::U8, Self::U32, Self::U64, Self::F32];

    /// The name a program gives it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::F32 => "f32",
        }
    }

    /// The type of that name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|native| native.name() == name)
    }

    /// Whether its values are integers.
    #[must_use]
    pub fn is_integer(self) -> bool {
        self != Self::F32
    }

    /// The least and the greatest integer it holds; `None` for a float.
    #[must_use]
    pub fn range(self) -> Option<(i128, i128)> {
        match self {
            Self::I32 => Some((i128::from(i32::MIN), i128::from(i32::MAX))),
            Self::I64 => Some((i128::from(i64::MIN), i128::from(i64::MAX))),
            Self::U8 => Some((0, i128::from(u8::MAX))),
            Self::U32 => Some((0, i128::from(u32::MAX))),
            Self::U64 => Some((0, i128::from(u64::MAX))),
            Self::F32 => None,
        }
    }

    /// Whether every value of this type is one of `target`, which an implicit conversion asks for.
    #[must_use]
    pub fn widens_to(self, target: Self) -> bool {
        match (self.range(), target.range()) {
            (Some((least, most)), Some((from, to))) => from <= least && most <= to,
            (None, None) => true,
            // Of the integers, only `u8` fits the 24 bits of precision of an `f32`.
            (Some(_), None) => self == Self::U8,
            (None, Some(_)) => false,
        }
    }

    /// Whether every value of this type is a `number`.
    #[must_use]
    pub fn widens_to_number(self) -> bool {
        !matches!(self, Self::I64 | Self::U64)
    }

    /// Whether a literal is a value of the type.
    ///
    /// # Errors
    ///
    /// Why it is none.
    pub fn takes_literal(self, literal: Literal) -> Result<(), Misfit> {
        let Some((least, most)) = self.range() else { return Ok(()) };
        match literal {
            Literal::Fraction => Err(Misfit::Fraction),
            Literal::Integer(value) if (least..=most).contains(&value) => Ok(()),
            Literal::Integer(_) | Literal::Huge => Err(Misfit::Range),
        }
    }

    /// The smallest native type both widen to.
    #[must_use]
    pub fn common(self, other: Self) -> Option<Self> {
        let holds = |target: &Self| self.widens_to(*target) && other.widens_to(*target);
        // The narrower ones first: an unsigned type that holds both is preferred to a signed one of twice its width.
        [Self::U8, Self::I32, Self::U32, Self::I64, Self::U64, Self::F32].into_iter().find(holds)
    }
}

/// The value of a numeric literal, exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Literal {
    /// An integer.
    Integer(i128),
    /// An integer too large for any type.
    Huge,
    /// A number with a fraction, or `-0`, which no integer type has.
    Fraction,
}

impl Literal {
    /// The value of the literal written `raw`, whose nearest `number` is `value`; `negative` under a unary minus.
    #[must_use]
    pub fn read(raw: &str, value: f64, negative: bool) -> Self {
        let digits: String = raw.chars().filter(|c| *c != '_').collect();
        let radix = match digits.get(..2).map(str::to_ascii_lowercase).as_deref() {
            Some("0x") => 16,
            Some("0o") => 8,
            Some("0b") => 2,
            _ => 10,
        };
        let whole = if radix == 10 { &digits[..] } else { &digits[2..] };
        let exact = match i128::from_str_radix(whole, radix) {
            Ok(exact) => Self::Integer(exact),
            Err(_) if value.fract() != 0.0 => return Self::Fraction,
            Err(_) => Self::of_number(value),
        };
        match exact {
            Self::Integer(0) if negative => Self::Integer(0),
            Self::Integer(exact) if negative => Self::Integer(-exact),
            other => other,
        }
    }

    /// The value of a `number`, such as the one of `1e3`.
    #[must_use]
    pub fn of_number(value: f64) -> Self {
        const LIMIT: f64 = 1e30;
        if value.fract() != 0.0 {
            Self::Fraction
        } else if value.abs() < LIMIT {
            format!("{value:.0}").parse().map_or(Self::Huge, Self::Integer)
        } else {
            Self::Huge
        }
    }
}

/// The numeric literal `expr` is, and whether a minus is written before it.
fn written(expr: &Expr) -> Option<(&Number, bool)> {
    match crate::flow::unparenthesized(expr) {
        Expr::Lit(Lit::Num(number)) => Some((number, false)),
        Expr::Unary(UnaryExpr { op: op @ (UnaryOp::Minus | UnaryOp::Plus), arg, .. }) => match arg.as_ref() {
            Expr::Lit(Lit::Num(number)) => Some((number, *op == UnaryOp::Minus)),
            _ => None,
        },
        _ => None,
    }
}

/// The exact value of the numeric literal `expr` writes, with its sign.
#[must_use]
pub fn literal_of(expr: &Expr) -> Option<Literal> {
    let (number, negative) = written(expr)?;
    Some(Literal::read(number.raw.as_ref().map_or("", |raw| raw.as_ref()), number.value, negative))
}

/// The nearest `number` to the numeric literal `expr` writes.
#[must_use]
pub fn number_of(expr: &Expr) -> Option<f64> {
    written(expr).map(|(number, negative)| if negative { -number.value } else { number.value })
}

/// What `left op right` gives, where `None` is a `number`.
#[must_use]
pub fn operate(op: BinaryOp, left: Option<Native>, right: Option<Native>) -> Outcome {
    use BinaryOp::{BitAnd, BitOr, BitXor, Div, Exp, LShift, RShift, ZeroFillRShift};
    let of_number = |native: Option<Native>| native.is_none_or(Native::widens_to_number);
    match op {
        Div if (left, right) == (Some(Native::F32), Some(Native::F32)) => Outcome::Native(Native::F32),
        Div | Exp => Outcome::Number,
        BitAnd | BitOr | BitXor | LShift | RShift | ZeroFillRShift => bitwise(op, left, right),
        _ => match (left, right) {
            (Some(left), Some(right)) => left.common(right).map_or_else(
                || {
                    let both = left.widens_to_number() && right.widens_to_number();
                    if both { Outcome::Number } else { Outcome::Mixed }
                },
                Outcome::Native,
            ),
            _ if of_number(left) && of_number(right) => Outcome::Number,
            _ => Outcome::Mixed,
        },
    }
}

/// What a bitwise operator gives: a shift has the type of what it shifts, and with a `number` the operands are read as
/// ECMAScript does.
fn bitwise(op: BinaryOp, left: Option<Native>, right: Option<Native>) -> Outcome {
    let shifts = matches!(op, BinaryOp::LShift | BinaryOp::RShift | BinaryOp::ZeroFillRShift);
    let integer = |native: Option<Native>| native.filter(|native| native.is_integer());
    match (integer(left), integer(right)) {
        (Some(left), _) if shifts => Outcome::Native(left),
        (None, _) if shifts => Outcome::Number,
        (Some(left), Some(right)) => left.common(right).map_or(Outcome::Mixed, Outcome::Native),
        (Some(wide), None) | (None, Some(wide)) if !wide.widens_to_number() => Outcome::Mixed,
        _ => Outcome::Number,
    }
}
