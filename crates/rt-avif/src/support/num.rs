//! The numbers that a pixel and a coefficient are, with the traits of `num-traits` that `rav1e` uses.

use std::ops::{Add, BitAnd, BitOr, BitXor, Mul, Neg, Not, Shl, Shr, Sub};

/// A conversion like the one of `as`.
pub trait AsPrimitive<T: Copy>: Copy {
    fn as_(self) -> T;
}

pub trait PrimInt:
    Copy
    + Ord
    + Not<Output = Self>
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + BitAnd<Output = Self>
    + BitOr<Output = Self>
    + BitXor<Output = Self>
    + Shl<usize, Output = Self>
    + Shr<usize, Output = Self>
{
    fn zero() -> Self;
    fn leading_zeros(self) -> u32;
    fn to_i32(&self) -> Option<i32>;
    fn to_u32(&self) -> Option<u32>;
}

pub trait Signed: PrimInt + Neg<Output = Self> {
    fn abs(&self) -> Self;
}

macro_rules! as_primitive {
    ($from:ty => $($to:ty),*) => {
        $(impl AsPrimitive<$to> for $from {
            #[inline(always)]
            #[allow(clippy::unnecessary_cast)]
            fn as_(self) -> $to {
                self as $to
            }
        })*
    };
}
macro_rules! prim_int {
    ($($of:ty),*) => {
        $(as_primitive!($of => u8, i8, u16, i16, u32, i32, u64, i64, usize, isize, f32, f64);
        impl PrimInt for $of {
            #[inline(always)]
            fn zero() -> Self {
                0
            }
            #[inline(always)]
            fn leading_zeros(self) -> u32 {
                <$of>::leading_zeros(self)
            }
            #[inline(always)]
            fn to_i32(&self) -> Option<i32> {
                i32::try_from(*self).ok()
            }
            #[inline(always)]
            fn to_u32(&self) -> Option<u32> {
                u32::try_from(*self).ok()
            }
        })*
    };
}
macro_rules! signed {
    ($($of:ty),*) => {
        $(impl Signed for $of {
            #[inline(always)]
            fn abs(&self) -> Self {
                <$of>::abs(*self)
            }
        })*
    };
}
prim_int!(u8, i8, u16, i16, u32, i32, u64, i64, usize, isize);
signed!(i8, i16, i32, i64, isize);
