use crate::atoms::{Atom, Wtf8Atom};
use crate::common::{DUMMY_SP, Span, util::take::Take};
use std::{
    borrow::Cow,
    fmt::{self, Display, Formatter},
    hash::{Hash, Hasher},
};

use crate::ast::{BigIntValue, jsx::JSXText};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Lit {
    Str(Str),

    Bool(Bool),

    Null(Null),

    Num(Number),

    BigInt(BigInt),

    Regex(Regex),

    JSXText(JSXText),
}

impl crate::common::Spanned for Lit {
    fn span(&self) -> crate::common::Span {
        match self {
            Lit::Str(f0) => crate::common::Spanned::span(f0),
            Lit::Bool(f0) => crate::common::Spanned::span(f0),
            Lit::Null(f0) => crate::common::Spanned::span(f0),
            Lit::Num(f0) => crate::common::Spanned::span(f0),
            Lit::BigInt(f0) => crate::common::Spanned::span(f0),
            Lit::Regex(f0) => crate::common::Spanned::span(f0),
            Lit::JSXText(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Str> for Lit {
    fn from(v: Str) -> Self {
        Lit::Str(v)
    }
}

impl From<Bool> for Lit {
    fn from(v: Bool) -> Self {
        Lit::Bool(v)
    }
}

impl From<Null> for Lit {
    fn from(v: Null) -> Self {
        Lit::Null(v)
    }
}

impl From<Number> for Lit {
    fn from(v: Number) -> Self {
        Lit::Num(v)
    }
}

impl From<BigInt> for Lit {
    fn from(v: BigInt) -> Self {
        Lit::BigInt(v)
    }
}

impl From<Regex> for Lit {
    fn from(v: Regex) -> Self {
        Lit::Regex(v)
    }
}

impl From<JSXText> for Lit {
    fn from(v: JSXText) -> Self {
        Lit::JSXText(v)
    }
}

impl Lit {
    pub fn is_str(&self) -> bool {
        matches!(self, Lit::Str(..))
    }

    pub fn as_str(&self) -> Option<&Str> {
        match self {
            Lit::Str(v) => Some(v),
            _ => None,
        }
    }
}

macro_rules! bridge_lit_from {
    ($bridge: ty, $src:ty) => {
        bridge_expr_from!(crate::ast::Lit, $src);
        bridge_from!(Lit, $bridge, $src);
    };
}

bridge_expr_from!(Lit, Str);
bridge_expr_from!(Lit, Bool);
bridge_expr_from!(Lit, Number);
bridge_expr_from!(Lit, BigInt);
bridge_expr_from!(Lit, Regex);
bridge_expr_from!(Lit, Null);
bridge_expr_from!(Lit, JSXText);

bridge_lit_from!(Str, &'_ str);
bridge_lit_from!(Str, Atom);
bridge_lit_from!(Str, Wtf8Atom);
bridge_lit_from!(Str, Cow<'_, str>);
bridge_lit_from!(Str, String);
bridge_lit_from!(Bool, bool);
bridge_lit_from!(Number, f64);
bridge_lit_from!(Number, usize);
bridge_lit_from!(BigInt, BigIntValue);

impl Lit {
    pub fn set_span(&mut self, span: Span) {
        match self {
            Lit::Str(s) => s.span = span,
            Lit::Bool(b) => b.span = span,
            Lit::Null(n) => n.span = span,
            Lit::Num(n) => n.span = span,
            Lit::BigInt(n) => n.span = span,
            Lit::Regex(n) => n.span = span,
            Lit::JSXText(n) => n.span = span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BigInt {
    pub span: Span,
    pub value: Box<BigIntValue>,

    /// Use `None` value only for transformations to avoid recalculate
    /// characters in big integer
    pub raw: Option<Atom>,
}

impl crate::common::Spanned for BigInt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl From<BigIntValue> for BigInt {
    #[inline]
    fn from(value: BigIntValue) -> Self {
        BigInt {
            span: DUMMY_SP,
            value: Box::new(value),
            raw: None,
        }
    }
}

/// A string literal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Str {
    pub span: Span,

    pub value: Wtf8Atom,

    /// Use `None` value only for transformations to avoid recalculate escaped
    /// characters in strings
    pub raw: Option<Atom>,
}

impl crate::common::Spanned for Str {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Str {
    fn dummy() -> Self {
        Str {
            span: DUMMY_SP,
            value: Wtf8Atom::default(),
            raw: None,
        }
    }
}

impl Str {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
    }
}

impl From<Atom> for Str {
    #[inline]
    fn from(value: Atom) -> Self {
        Str {
            span: DUMMY_SP,
            value: value.into(),
            raw: None,
        }
    }
}

impl From<Wtf8Atom> for Str {
    #[inline]
    fn from(value: Wtf8Atom) -> Self {
        Str {
            span: DUMMY_SP,
            value,
            raw: None,
        }
    }
}

bridge_from!(Str, Atom, &'_ str);
bridge_from!(Str, Atom, String);
bridge_from!(Str, Atom, Cow<'_, str>);

/// A boolean literal.
///
///
/// # Creation
///
/// If you are creating a boolean literal with a dummy span, please use
/// `true.into()` or `false.into()`, instead of creating this struct directly.
///
/// All of `Box<Expr>`, `Expr`, `Lit`, `Bool` implements `From<bool>`.
#[derive(Clone, Debug, PartialEq, Copy, Eq, Hash)]
pub struct Bool {
    pub span: Span,
    pub value: bool,
}

impl crate::common::Spanned for Bool {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Bool {
    fn dummy() -> Self {
        Bool {
            span: DUMMY_SP,
            value: false,
        }
    }
}

impl From<bool> for Bool {
    #[inline]
    fn from(value: bool) -> Self {
        Bool {
            span: DUMMY_SP,
            value,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Copy, Eq, Hash)]
pub struct Null {
    pub span: Span,
}

impl crate::common::Spanned for Null {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Null {
    fn dummy() -> Self {
        Null { span: DUMMY_SP }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Regex {
    pub span: Span,

    pub exp: Atom,

    pub flags: Atom,
}

impl crate::common::Spanned for Regex {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Regex {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            exp: Default::default(),
            flags: Default::default(),
        }
    }
}

/// A numeric literal.
///
///
/// # Creation
///
/// If you are creating a numeric literal with a dummy span, please use
/// `literal.into()`, instead of creating this struct directly.
///
/// All of `Box<Expr>`, `Expr`, `Lit`, `Number` implements `From<64>` and
/// `From<usize>`.

#[derive(Clone, Debug)]
pub struct Number {
    pub span: Span,
    /// The numeric value, including `NaN` and positive or negative infinity.
    ///
    /// Equality treats all `NaN` representations as equal and distinguishes
    /// positive and negative zero.
    pub value: f64,

    /// Use `None` value only for transformations to avoid recalculate
    /// characters in number literal
    pub raw: Option<Atom>,
}

impl crate::common::Spanned for Number {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.span == other.span && number_value_eq(self.value, other.value) && self.raw == other.raw
    }
}

impl Eq for Number {}

impl Hash for Number {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.span.hash(state);
        canonical_number_bits(self.value).hash(state);
        self.raw.hash(state);
    }
}

/// Compares numeric values using the equality semantics required by `Number`.
///
/// NaN payloads are not observable in ECMAScript, while the sign of zero is.
#[inline]
fn number_value_eq(left: f64, right: f64) -> bool {
    // Compare bits so positive and negative zero remain distinct.
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

/// Returns bits consistent with [`number_value_eq`].
///
/// This follows the NaN canonicalization used by `ordered-float`, but retains
/// the sign bit of zero.
#[inline]
fn canonical_number_bits(value: f64) -> u64 {
    const CANONICAL_NAN_BITS: u64 = 0x7ff8_0000_0000_0000;

    if value.is_nan() {
        CANONICAL_NAN_BITS
    } else {
        value.to_bits()
    }
}

impl Display for Number {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.value.is_infinite() {
            if self.value.is_sign_positive() {
                Display::fmt("Infinity", f)
            } else {
                Display::fmt("-Infinity", f)
            }
        } else {
            Display::fmt(&self.value, f)
        }
    }
}

impl From<f64> for Number {
    #[inline]
    fn from(value: f64) -> Self {
        Number {
            span: DUMMY_SP,
            value,
            raw: None,
        }
    }
}

impl From<usize> for Number {
    #[inline]
    fn from(value: usize) -> Self {
        Number {
            span: DUMMY_SP,
            value: value as _,
            raw: None,
        }
    }
}
