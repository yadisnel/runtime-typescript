//! A value of one of two types, in place of the `either` crate (006 research R4).

/// The left or the right value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Either<L, R> {
    /// The left value.
    Left(L),
    /// The right value.
    Right(R),
}
