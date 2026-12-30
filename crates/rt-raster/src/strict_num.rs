//! Numbers of 32 bits with limits, which have an order because none of them is NaN.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::Mul;

/// A finite number.
#[derive(Clone, Copy, Debug, Default)]
#[repr(transparent)]
pub struct FiniteF32(f32);

impl FiniteF32 {
    /// One half.
    pub const HALF: Self = Self(0.5);

    /// `n`, or nothing when it is an infinity or NaN.
    #[must_use]
    pub fn new(n: f32) -> Option<Self> {
        n.is_finite().then_some(Self(n))
    }

    /// The number.
    #[must_use]
    pub const fn get(&self) -> f32 {
        self.0
    }
}

impl PartialEq for FiniteF32 {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for FiniteF32 {}

impl Hash for FiniteF32 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // The sum is 0 for -0, which is equal to it.
        (self.0 + 0.0).to_bits().hash(state);
    }
}

impl PartialOrd for FiniteF32 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FiniteF32 {
    fn cmp(&self, other: &Self) -> Ordering {
        // `total_cmp` would put -0 before 0, which are equal here.
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

/// A finite number that is 0 or more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct PositiveF32(FiniteF32);

impl PositiveF32 {
    /// 0.
    pub const ZERO: Self = Self(FiniteF32(0.0));

    /// `n`, or nothing when it is not finite or is below 0.
    #[must_use]
    pub fn new(n: f32) -> Option<Self> {
        FiniteF32::new(n).filter(|_| n >= 0.0).map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(&self) -> f32 {
        self.0.get()
    }
}

/// A finite number above 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct NonZeroPositiveF32(FiniteF32);

impl NonZeroPositiveF32 {
    /// `n`, or nothing when it is not finite and above 0.
    #[must_use]
    pub fn new(n: f32) -> Option<Self> {
        FiniteF32::new(n).filter(|_| n > 0.0).map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(&self) -> f32 {
        self.0.get()
    }
}

/// A number from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct NormalizedF32(FiniteF32);

impl NormalizedF32 {
    /// 0.
    pub const ZERO: Self = Self(FiniteF32(0.0));
    /// 1.
    pub const ONE: Self = Self(FiniteF32(1.0));

    /// `n`, or nothing when it is not from 0 to 1.
    #[must_use]
    pub fn new(n: f32) -> Option<Self> {
        (0.0..=1.0).contains(&n).then_some(Self(FiniteF32(n)))
    }

    /// The nearest number from 0 to 1, which is 0 for an infinity or NaN.
    #[must_use]
    pub fn new_clamped(n: f32) -> Self {
        if n.is_finite() { Self(FiniteF32(n.clamp(0.0, 1.0))) } else { Self::ZERO }
    }

    /// `n` of 255.
    #[must_use]
    pub fn new_u8(n: u8) -> Self {
        Self(FiniteF32(f32::from(n) / f32::from(u8::MAX)))
    }

    /// The nearest number of 255.
    #[must_use]
    pub fn to_u8(self) -> u8 {
        (self.get() * f32::from(u8::MAX) + 0.5) as u8
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0.get()
    }
}

impl Mul for NormalizedF32 {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self::new_clamped(self.get() * other.get())
    }
}

/// How many numbers of its type there are between two of them.
pub trait Ulps {
    /// What counts them.
    type U;

    /// The numbers from `other` to this one.
    fn ulps(&self, other: &Self) -> Self::U;
}

/// The comparison of two numbers that may differ by a few of the numbers of their type.
pub trait ApproxEqUlps {
    /// The type of the numbers.
    type Flt: Ulps;

    /// Whether there are at most `ulps` numbers between both, which have the same sign.
    fn approx_eq_ulps(&self, other: &Self, ulps: <Self::Flt as Ulps>::U) -> bool;

    /// The opposite.
    fn approx_ne_ulps(&self, other: &Self, ulps: <Self::Flt as Ulps>::U) -> bool {
        !self.approx_eq_ulps(other, ulps)
    }
}

macro_rules! ulps {
    ($float:ty, $count:ty) => {
        impl Ulps for $float {
            type U = $count;

            fn ulps(&self, other: &Self) -> $count {
                self.to_bits().cast_signed().wrapping_sub(other.to_bits().cast_signed())
            }
        }

        impl ApproxEqUlps for $float {
            type Flt = Self;

            fn approx_eq_ulps(&self, other: &Self, ulps: $count) -> bool {
                // The two zeros are far apart.
                self == other
                    || self.is_sign_positive() == other.is_sign_positive() && (-ulps..=ulps).contains(&self.ulps(other))
            }
        }
    };
}

ulps!(f32, i32);
ulps!(f64, i64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_that_are_close_are_equal() {
        let next = f32::from_bits(1.0_f32.to_bits() + 4);
        assert!(1.0_f32.approx_eq_ulps(&next, 4) && next.approx_eq_ulps(&1.0, 4));
        assert!(1.0_f32.approx_ne_ulps(&next, 3));
        assert!(0.0_f64.approx_eq_ulps(&-0.0, 0));
        assert!(f64::MIN_POSITIVE.approx_ne_ulps(&-f64::MIN_POSITIVE, 4));
        assert!(f32::NAN.approx_ne_ulps(&1.0, 4));
    }

    #[test]
    fn a_positive_number_may_be_zero() {
        assert_eq!(PositiveF32::new(0.0), Some(PositiveF32::ZERO));
        assert_eq!(PositiveF32::new(3.0).map(|n| n.get()), Some(3.0));
        assert!([-1.0, f32::NAN, f32::INFINITY].iter().all(|n| PositiveF32::new(*n).is_none()));
    }

    #[test]
    fn a_number_out_of_its_limits_is_none() {
        assert!(FiniteF32::new(f32::NAN).is_none());
        assert!(FiniteF32::new(f32::INFINITY).is_none());
        assert!(NonZeroPositiveF32::new(0.0).is_none());
        assert!(NonZeroPositiveF32::new(f32::NAN).is_none());
        assert!(NormalizedF32::new(1.5).is_none());
        assert!(NormalizedF32::new(-0.1).is_none());
        assert_eq!(NonZeroPositiveF32::new(2.0).map(|n| n.get()), Some(2.0));
    }

    #[test]
    fn a_clamped_number_is_in_its_limits() {
        let clamped = |n| NormalizedF32::new_clamped(n).get();
        assert_eq!([clamped(-1.0), clamped(0.5), clamped(2.0), clamped(f32::NAN)], [0.0, 0.5, 1.0, 0.0]);
        assert_eq!(NormalizedF32::new_u8(u8::MAX), NormalizedF32::ONE);
    }

    #[test]
    fn a_product_is_in_its_limits() {
        let half = NormalizedF32::new_clamped(0.5);
        assert_eq!((half * half).get(), 0.25);
        assert_eq!(half * NormalizedF32::ONE, half);
    }

    #[test]
    fn the_two_zeros_are_equal() {
        let hash = |n: f32| {
            std::hash::BuildHasher::hash_one(
                &std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default(),
                FiniteF32(n),
            )
        };
        assert_eq!(hash(0.0), hash(-0.0));
        assert_eq!(FiniteF32(0.0).cmp(&FiniteF32(-0.0)), Ordering::Equal);
        assert!(FiniteF32(1.0) > FiniteF32(-1.0));
    }
}
