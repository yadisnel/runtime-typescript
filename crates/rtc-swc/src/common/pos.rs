//! Positions in source text: [`BytePos`], [`Span`], [`SyntaxContext`] and [`Spanned`], from `swc_common::syntax_pos`,
//! `hygiene` and `pos` at `da79677`, with the parts the parser uses. The `Debug` text is the original's.

use std::borrow::Cow;
use std::fmt;
use std::ops::{Add, Sub};

/// Positions from this one up are reserved for comments.
const DUMMY_RESERVE: u32 = u32::MAX - 2_u32.pow(16);

/// A byte offset in the source text. 0 is a synthesized position.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct BytePos(pub u32);

impl BytePos {
    /// Dummy position, for synthesized spans.
    pub const DUMMY: Self = BytePos(0);
    /// Placeholders, where a name is required but never referenced.
    pub const PLACEHOLDER: Self = BytePos(u32::MAX - 2);
    /// Reserved for `/* #__PURE__ */` comments.
    pub const PURE: Self = BytePos(u32::MAX - 1);
    /// A position made up by a transformation.
    pub const SYNTHESIZED: Self = BytePos(u32::MAX);

    /// Whether the position is synthesized.
    pub(crate) const fn is_dummy(self) -> bool {
        self.0 == 0
    }

    /// Whether the position is the one reserved for `/* #__PURE__ */`.
    pub(crate) const fn is_pure(self) -> bool {
        self.0 == Self::PURE.0
    }
}

impl Add for BytePos {
    type Output = BytePos;

    fn add(self, rhs: BytePos) -> BytePos {
        BytePos(self.0 + rhs.0)
    }
}

impl Sub for BytePos {
    type Output = BytePos;

    fn sub(self, rhs: BytePos) -> BytePos {
        BytePos(self.0 - rhs.0)
    }
}

/// A range of the source text.
#[derive(Clone, Copy, Hash, PartialEq, Eq, Ord, PartialOrd, Default)]
pub struct Span {
    /// The first byte.
    pub lo: BytePos,
    /// The byte after the last one.
    pub hi: BytePos,
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.lo.0, self.hi.0)
    }
}

/// The span of synthesized nodes.
pub const DUMMY_SP: Span = Span {
    lo: BytePos::DUMMY,
    hi: BytePos::DUMMY,
};

impl From<(BytePos, BytePos)> for Span {
    fn from(sp: (BytePos, BytePos)) -> Self {
        Span::new(sp.0, sp.1)
    }
}

impl Span {
    /// The span from `lo` to `hi`, in either order.
    pub(crate) fn new(mut lo: BytePos, mut hi: BytePos) -> Self {
        if lo > hi {
            std::mem::swap(&mut lo, &mut hi);
        }
        Span { lo, hi }
    }

    /// The span from `lo` to `hi`, which are in order.
    pub(crate) fn new_with_checked(lo: BytePos, hi: BytePos) -> Self {
        debug_assert!(lo <= hi, "lo: {lo:#?}, hi: {hi:#?}");
        Span { lo, hi }
    }

    /// The first byte.
    pub(crate) fn lo(self) -> BytePos {
        self.lo
    }

    /// The byte after the last one.
    pub(crate) fn hi(self) -> BytePos {
        self.hi
    }

    /// This span with `lo` as its start.
    pub(crate) fn with_lo(&self, lo: BytePos) -> Span {
        Span::new(lo, self.hi)
    }

    /// This span with `hi` as its end.
    pub(crate) fn with_hi(&self, hi: BytePos) -> Span {
        Span::new(self.lo, hi)
    }

    /// Whether the span starts at the position reserved for `/* #__PURE__ */`.
    pub(crate) fn is_pure(self) -> bool {
        self.lo.is_pure()
    }

    /// Whether this is the span of a synthesized node.
    pub(crate) fn is_dummy(self) -> bool {
        self.lo.0 == 0 && self.hi.0 == 0 || self.lo.0 >= DUMMY_RESERVE
    }

    /// The span from the start of `self` to the end of `end`.
    pub(crate) fn to(self, end: Span) -> Span {
        Span::new(
            std::cmp::min(self.lo, end.lo),
            std::cmp::max(self.hi, end.hi),
        )
    }
}

/// The hygiene context of an identifier; the parser leaves it empty.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SyntaxContext(u32);

impl SyntaxContext {
    /// The empty context.
    pub(crate) const fn empty() -> Self {
        SyntaxContext(0)
    }

    /// The context of the binding of this number: rt's own passes tell two bindings of one name with it (043).
    pub const fn of_binding(number: u32) -> Self {
        SyntaxContext(number)
    }

    /// The number of the binding, 0 when no pass gave one.
    pub const fn binding(self) -> u32 {
        self.0
    }
}

impl fmt::Debug for SyntaxContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// A node with a position in the source.
pub trait Spanned {
    /// The node's span.
    fn span(&self) -> Span;

    /// The node's first byte.
    fn span_lo(&self) -> BytePos {
        self.span().lo
    }

    /// The byte after the node's last one.
    fn span_hi(&self) -> BytePos {
        self.span().hi
    }
}

impl<T: Spanned + Clone> Spanned for Cow<'_, T> {
    fn span(&self) -> Span {
        (**self).span()
    }
}

impl Spanned for Span {
    fn span(&self) -> Span {
        *self
    }
}

impl<S: Spanned> Spanned for Option<S> {
    fn span(&self) -> Span {
        match self {
            Some(s) => s.span(),
            None => DUMMY_SP,
        }
    }
}

impl<S: ?Sized + Spanned> Spanned for Box<S> {
    fn span(&self) -> Span {
        <S as Spanned>::span(self)
    }
}

impl<S: ?Sized + Spanned> Spanned for &S {
    fn span(&self) -> Span {
        <S as Spanned>::span(self)
    }
}
