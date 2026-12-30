//! Vectors of numbers over arrays, with the names of `fearless_simd` that the kernels of the filters use. The compiler
//! turns the loops into vector instructions of the target.

#![allow(non_camel_case_types)]

use std::array::from_fn;
use std::ops::{Add, AddAssign, BitAnd, BitOr, Deref, Div, Mul, Neg, Not, Shl, Shr, Sub};

/// Eight `f32`.
pub type f32x8<S> = Lanes<f32, 8, S>;
/// Four `f32`.
pub type f32x4<S> = Lanes<f32, 4, S>;
/// Eight `i32`.
pub type i32x8<S> = Lanes<i32, 8, S>;
/// Eight `u32`.
pub type u32x8<S> = Lanes<u32, 8, S>;
/// Sixteen `i16`.
pub type i16x16<S> = Lanes<i16, 16, S>;
/// Sixteen `u16`.
pub type u16x16<S> = Lanes<u16, 16, S>;
/// Thirty-two `u8`.
pub type u8x32<S> = Lanes<u8, 32, S>;

/// The instructions that a kernel runs with.
pub trait Simd: Copy {
    /// Runs `kernel`.
    #[inline(always)]
    fn vectorize<R>(self, kernel: impl FnOnce() -> R) -> R {
        kernel()
    }

    /// Sixteen times `value`.
    #[inline(always)]
    fn splat_i16x16(self, value: i16) -> i16x16<Self> {
        Lanes::splat(self, value)
    }

    /// The lanes in the even places of `a` and then `b`, and those in the odd ones.
    #[inline(always)]
    fn deinterleave_u32x8(self, a: u32x8<Self>, b: u32x8<Self>) -> (u32x8<Self>, u32x8<Self>) {
        (a.unzip_low(b), a.unzip_high(b))
    }

    /// The lanes of `a` and `b` in turns: the first half and the second one.
    #[inline(always)]
    fn interleave_u32x8(self, a: u32x8<Self>, b: u32x8<Self>) -> (u32x8<Self>, u32x8<Self>) {
        a.interleave(b)
    }
}

/// The only instructions: those that the compiler gives to a loop.
#[derive(Clone, Copy, Debug)]
pub struct Loops;

impl Simd for Loops {}

/// `N` numbers.
#[derive(Clone, Copy, Debug)]
pub struct Lanes<T, const N: usize, S> {
    lanes: [T; N],
    /// The instructions that it was made with.
    pub simd: S,
}

/// For each lane, whether something is so.
#[derive(Clone, Copy, Debug)]
pub struct Mask<const N: usize>([bool; N]);

/// A number of a lane.
pub trait Lane: Copy + PartialOrd {
    /// The lower one.
    fn lower(self, other: Self) -> Self;
    /// The higher one.
    fn higher(self, other: Self) -> Self;
}

/// One number for every lane, or one for each.
pub trait IntoLanes<T, const N: usize> {
    /// The number of each lane.
    fn into_lanes(self) -> [T; N];
}

impl<T: Lane, const N: usize> IntoLanes<T, N> for T {
    #[inline(always)]
    fn into_lanes(self) -> [T; N] {
        [self; N]
    }
}

impl<T, const N: usize, S> IntoLanes<T, N> for Lanes<T, N, S> {
    #[inline(always)]
    fn into_lanes(self) -> [T; N] {
        self.lanes
    }
}

impl<T, const N: usize, S> Deref for Lanes<T, N, S> {
    type Target = [T; N];

    #[inline(always)]
    fn deref(&self) -> &[T; N] {
        &self.lanes
    }
}

impl<const N: usize> Mask<N> {
    /// The lane of `yes` where it is so, and that of `no` where it is not.
    #[inline(always)]
    pub fn select<T: Copy, S>(self, yes: Lanes<T, N, S>, no: Lanes<T, N, S>) -> Lanes<T, N, S> {
        Lanes { lanes: from_fn(|i| if self.0[i] { yes.lanes[i] } else { no.lanes[i] }), simd: yes.simd }
    }
}

impl<T: Lane, const N: usize, S: Simd> Lanes<T, N, S> {
    /// These numbers.
    #[inline(always)]
    pub fn simd_from(simd: S, lanes: [T; N]) -> Self {
        Lanes { lanes, simd }
    }

    /// `value` in every lane.
    #[inline(always)]
    pub fn splat(simd: S, value: T) -> Self {
        Lanes { lanes: [value; N], simd }
    }

    /// The numbers of `slice`, which has as many as lanes.
    #[inline(always)]
    pub fn from_slice(simd: S, slice: &[T]) -> Self {
        let slice = &slice[..N];
        Lanes { lanes: from_fn(|i| slice[i]), simd }
    }

    /// Writes the numbers in `slice`, which has as many as lanes.
    #[inline(always)]
    pub fn store_slice(self, slice: &mut [T]) {
        slice.copy_from_slice(&self.lanes);
    }

    /// The numbers.
    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        &self.lanes
    }

    #[inline(always)]
    fn with(self, other: impl IntoLanes<T, N>, f: impl Fn(T, T) -> T) -> Self {
        let other = other.into_lanes();
        Lanes { lanes: from_fn(|i| f(self.lanes[i], other[i])), simd: self.simd }
    }

    #[inline(always)]
    fn map(self, f: impl Fn(T) -> T) -> Self {
        Lanes { lanes: self.lanes.map(f), simd: self.simd }
    }

    /// The lower number of each lane.
    #[inline(always)]
    pub fn min(self, other: impl IntoLanes<T, N>) -> Self {
        self.with(other, T::lower)
    }

    /// The higher number of each lane.
    #[inline(always)]
    pub fn max(self, other: impl IntoLanes<T, N>) -> Self {
        self.with(other, T::higher)
    }

    #[inline(always)]
    fn compare(self, other: impl IntoLanes<T, N>, is: impl Fn(&T, &T) -> bool) -> Mask<N> {
        let other = other.into_lanes();
        Mask(from_fn(|i| is(&self.lanes[i], &other[i])))
    }

    /// Where it is less than `other`.
    #[inline(always)]
    pub fn simd_lt(self, other: impl IntoLanes<T, N>) -> Mask<N> {
        self.compare(other, T::lt)
    }

    /// Where it is not more than `other`.
    #[inline(always)]
    pub fn simd_le(self, other: impl IntoLanes<T, N>) -> Mask<N> {
        self.compare(other, T::le)
    }

    /// Where it is more than `other`.
    #[inline(always)]
    pub fn simd_gt(self, other: impl IntoLanes<T, N>) -> Mask<N> {
        self.compare(other, T::gt)
    }

    /// Where it is not less than `other`.
    #[inline(always)]
    pub fn simd_ge(self, other: impl IntoLanes<T, N>) -> Mask<N> {
        self.compare(other, T::ge)
    }

    /// The lanes in the even places of this one and then `other`.
    #[inline(always)]
    pub fn unzip_low(self, other: Self) -> Self {
        let at = |i: usize| if i < N / 2 { self.lanes[2 * i] } else { other.lanes[2 * i - N] };
        Lanes { lanes: from_fn(at), simd: self.simd }
    }

    /// The lanes in the odd places of this one and then `other`.
    #[inline(always)]
    pub fn unzip_high(self, other: Self) -> Self {
        let at = |i: usize| if i < N / 2 { self.lanes[2 * i + 1] } else { other.lanes[2 * i + 1 - N] };
        Lanes { lanes: from_fn(at), simd: self.simd }
    }

    /// The lanes of this one and `other` in turns: the first half and the second one.
    #[inline(always)]
    pub fn interleave(self, other: Self) -> (Self, Self) {
        let at = |i: usize| if i.is_multiple_of(2) { self.lanes[i / 2] } else { other.lanes[i / 2] };
        (Lanes { lanes: from_fn(at), simd: self.simd }, Lanes { lanes: from_fn(|i| at(i + N)), simd: self.simd })
    }
}

macro_rules! lane {
    ($($number:ident)*) => {$(
        impl Lane for $number {
            #[inline(always)]
            fn lower(self, other: Self) -> Self {
                self.min(other)
            }

            #[inline(always)]
            fn higher(self, other: Self) -> Self {
                self.max(other)
            }
        }
    )*};
}
lane!(f32 i32 u32 i16 u16 u8);

macro_rules! operator {
    ($($number:ident $trait:ident $method:ident $of:expr;)*) => {$(
        impl<const N: usize, S: Simd> $trait for Lanes<$number, N, S> {
            type Output = Self;

            #[inline(always)]
            fn $method(self, other: Self) -> Self {
                self.with(other, $of)
            }
        }

        impl<const N: usize, S: Simd> $trait<$number> for Lanes<$number, N, S> {
            type Output = Self;

            #[inline(always)]
            fn $method(self, other: $number) -> Self {
                self.with(other, $of)
            }
        }

        impl<const N: usize, S: Simd> $trait<Lanes<$number, N, S>> for $number {
            type Output = Lanes<$number, N, S>;

            #[inline(always)]
            fn $method(self, other: Lanes<$number, N, S>) -> Lanes<$number, N, S> {
                Lanes::splat(other.simd, self).with(other, $of)
            }
        }
    )*};
}
operator! {
    f32 Add add f32::add;
    f32 Sub sub f32::sub;
    f32 Mul mul f32::mul;
    f32 Div div f32::div;
    u16 Add add u16::wrapping_add;
    u16 Sub sub u16::wrapping_sub;
    u16 Mul mul u16::wrapping_mul;
    u16 BitAnd bitand u16::bitand;
    u16 BitOr bitor u16::bitor;
    i32 Add add i32::wrapping_add;
    i32 Sub sub i32::wrapping_sub;
    u32 BitAnd bitand u32::bitand;
    u32 BitOr bitor u32::bitor;
}

macro_rules! shift {
    ($($number:ident)*) => {$(
        impl<const N: usize, S: Simd> Shl<u32> for Lanes<$number, N, S> {
            type Output = Self;

            #[inline(always)]
            fn shl(self, bits: u32) -> Self {
                self.map(|lane| lane << bits)
            }
        }

        impl<const N: usize, S: Simd> Shr<u32> for Lanes<$number, N, S> {
            type Output = Self;

            #[inline(always)]
            fn shr(self, bits: u32) -> Self {
                self.map(|lane| lane >> bits)
            }
        }
    )*};
}
shift!(u16 u32 i32);

impl<S: Simd> AddAssign for u16x16<S> {
    #[inline(always)]
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl<S: Simd> Neg for f32x8<S> {
    type Output = Self;

    #[inline(always)]
    fn neg(self) -> Self {
        self.map(f32::neg)
    }
}

impl<S: Simd> Not for u16x16<S> {
    type Output = Self;

    #[inline(always)]
    fn not(self) -> Self {
        self.map(u16::not)
    }
}

impl<S: Simd> u8x32<S> {
    /// The sum, or 255 when it does not fit.
    #[inline(always)]
    pub fn saturating_add(self, other: Self) -> Self {
        self.with(other, u8::saturating_add)
    }
}

impl<const N: usize, S: Simd> Lanes<f32, N, S> {
    /// This one times `factor` and more `term`.
    #[inline(always)]
    pub fn mul_add(self, factor: impl IntoLanes<f32, N>, term: impl IntoLanes<f32, N>) -> Self {
        self.with(factor, f32::mul).with(term, f32::add)
    }

    /// The square roots.
    #[inline(always)]
    pub fn sqrt(self) -> Self {
        self.map(f32::sqrt)
    }

    /// The numbers without their sign.
    #[inline(always)]
    pub fn abs(self) -> Self {
        self.map(f32::abs)
    }

    /// The whole numbers below.
    #[inline(always)]
    pub fn floor(self) -> Self {
        self.map(f32::floor)
    }

    /// The nearest whole numbers; a half goes away from zero.
    #[inline(always)]
    pub fn round(self) -> Self {
        self.map(f32::round)
    }
}

impl<S: Simd> f32x4<S> {
    /// These four and then `other`.
    #[inline(always)]
    pub fn combine(self, other: Self) -> f32x8<S> {
        let at = |i: usize| if i < 4 { self.lanes[i] } else { other.lanes[i - 4] };
        Lanes { lanes: from_fn(at), simd: self.simd }
    }
}

impl<S: Simd> f32x8<S> {
    /// The first four and the last four.
    #[inline(always)]
    pub fn split(self) -> (f32x4<S>, f32x4<S>) {
        let half = |first: usize| Lanes { lanes: from_fn(|i| self.lanes[first + i]), simd: self.simd };
        (half(0), half(4))
    }

    /// The numbers of `whole`.
    #[inline(always)]
    pub fn float_from(whole: i32x8<S>) -> Self {
        Lanes { lanes: whole.lanes.map(|lane| lane as f32), simd: whole.simd }
    }

    /// The numbers without their fraction.
    #[inline(always)]
    pub fn to_int<I: From<Whole<S>>>(self) -> I {
        I::from(Whole(Lanes { lanes: self.lanes.map(|lane| lane as i32), simd: self.simd }))
    }

    /// The bits of each number.
    #[inline(always)]
    pub fn to_bits(self) -> u32x8<S> {
        Lanes { lanes: self.lanes.map(f32::to_bits), simd: self.simd }
    }

    /// The numbers of these bits.
    #[inline(always)]
    pub fn from_bits(bits: u32x8<S>) -> Self {
        Lanes { lanes: bits.lanes.map(f32::from_bits), simd: bits.simd }
    }
}

/// What [`f32x8::to_int`] gives, whose type the caller names.
#[derive(Clone, Copy, Debug)]
pub struct Whole<S>(i32x8<S>);

impl<S> From<Whole<S>> for i32x8<S> {
    #[inline(always)]
    fn from(whole: Whole<S>) -> Self {
        whole.0
    }
}

/// Lanes of 256 bits, whose bytes are also lanes of other numbers.
pub trait Bits {
    /// The instructions.
    type Simd: Simd;
    /// The bytes.
    fn into_bytes(self) -> ([u8; 32], Self::Simd);
    /// The lanes of `bytes`.
    fn from_bytes(bytes: [u8; 32], simd: Self::Simd) -> Self;
}

impl<T, const N: usize, S: Simd> Lanes<T, N, S>
where
    Self: Bits<Simd = S>,
{
    /// The same bytes as other lanes.
    #[inline(always)]
    pub fn bitcast<B: Bits<Simd = S>>(self) -> B {
        let (bytes, simd) = self.into_bytes();
        B::from_bytes(bytes, simd)
    }
}

macro_rules! bits {
    ($($number:ident $lanes:literal $size:literal;)*) => {$(
        impl<S: Simd> Bits for Lanes<$number, $lanes, S> {
            type Simd = S;

            #[inline(always)]
            fn into_bytes(self) -> ([u8; 32], S) {
                let mut bytes = [0; 32];
                for (to, lane) in bytes.as_chunks_mut::<$size>().0.iter_mut().zip(self.lanes) {
                    *to = lane.to_le_bytes();
                }
                (bytes, self.simd)
            }

            #[inline(always)]
            fn from_bytes(bytes: [u8; 32], simd: S) -> Self {
                let chunks = bytes.as_chunks::<$size>().0;
                Lanes { lanes: from_fn(|i| $number::from_le_bytes(chunks[i])), simd }
            }
        }
    )*};
}
bits! {
    u8 32 1;
    u16 16 2;
    i16 16 2;
    u32 8 4;
    i32 8 4;
}

/// Runs a kernel with the only instructions there are.
macro_rules! dispatch {
    ($simd:pat => $kernel:expr) => {{
        let $simd = $crate::svg::lanes::Loops;
        $kernel
    }};
}
pub(crate) use dispatch;

#[cfg(test)]
mod tests {
    use super::{Loops, Simd as _, f32x4, f32x8, i32x8, u8x32, u16x16, u32x8};

    fn counted() -> u8x32<Loops> {
        u8x32::simd_from(Loops, std::array::from_fn(|i| i as u8))
    }

    #[test]
    fn the_bytes_are_the_lanes_of_other_numbers() {
        let wide: u16x16<Loops> = counted().bitcast();
        assert_eq!(wide[0], 0x0100);
        assert_eq!(wide.bitcast::<u32x8<Loops>>()[7], 0x1F1E_1D1C);
        assert_eq!(wide.bitcast::<u8x32<Loops>>().as_slice(), counted().as_slice());
    }

    #[test]
    fn lanes_are_put_apart_and_together() {
        let a = u32x8::simd_from(Loops, [0, 1, 2, 3, 4, 5, 6, 7]);
        let b = u32x8::simd_from(Loops, [8, 9, 10, 11, 12, 13, 14, 15]);
        let (even, odd) = Loops.deinterleave_u32x8(a, b);
        assert_eq!(*even, [0, 2, 4, 6, 8, 10, 12, 14]);
        assert_eq!(*odd, [1, 3, 5, 7, 9, 11, 13, 15]);
        let (low, high) = Loops.interleave_u32x8(even, odd);
        assert_eq!((*low, *high), (*a, *b));
        let (x, y) = f32x4::splat(Loops, 1.0).combine(f32x4::splat(Loops, 2.0)).split();
        assert_eq!((*x, *y), ([1.0; 4], [2.0; 4]));
    }

    #[test]
    fn whole_numbers_wrap_and_bytes_saturate() {
        let most = u16x16::splat(Loops, u16::MAX);
        assert_eq!((most + 2)[0], 1);
        assert_eq!((1 - most)[0], 2);
        assert_eq!((most * most)[3], 1);
        assert_eq!((!most | (most >> 8))[0], 0xFF);
        assert_eq!(counted().saturating_add(u8x32::splat(Loops, 250))[31], 255);
        assert_eq!(most.simd_le(5).select(most, most << 4)[0], 0xFFF0);
    }

    #[test]
    fn fractions_round_and_convert() {
        let x = f32x8::simd_from(Loops, [-2.5, -0.5, 0.5, 1.5, 2.25, 4.0, 9.0, -7.0]);
        assert_eq!(*x.round(), [-3.0, -1.0, 1.0, 2.0, 2.0, 4.0, 9.0, -7.0]);
        assert_eq!(*x.floor(), [-3.0, -1.0, 0.0, 1.0, 2.0, 4.0, 9.0, -7.0]);
        let whole = x.to_int::<i32x8<Loops>>();
        assert_eq!(*whole, [-2, 0, 0, 1, 2, 4, 9, -7]);
        assert_eq!(f32x8::float_from(whole)[7], -7.0);
        assert_eq!(*f32x8::from_bits(x.to_bits()), *x);
        assert_eq!(x.max(0.0).min(4.0).mul_add(2.0, 1.0)[6], 9.0);
        assert_eq!(x.abs().sqrt()[5], 2.0);
    }
}
