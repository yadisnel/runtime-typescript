//! An integer of 256 bits: the product of two coefficients of a `decimal`, before it is known to fit in one.

use std::cmp::Ordering;

const LIMBS: usize = 4;
const LIMB_BITS: u32 = u64::BITS;
const LOW_LIMB: u128 = (1 << LIMB_BITS) - 1;

/// The integer, its least significant limb first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wide([u64; LIMBS]);

/// The low and the high limb of `value`.
pub(crate) fn split(value: u128) -> [u64; 2] {
    [(value & LOW_LIMB) as u64, (value >> LIMB_BITS) as u64]
}

impl From<u128> for Wide {
    fn from(value: u128) -> Self {
        let [low, high] = split(value);
        Self([low, high, 0, 0])
    }
}

impl Wide {
    /// `a × b`.
    pub(crate) fn product(a: u128, b: u128) -> Self {
        let mut limbs = [0; LIMBS];
        for (i, left) in split(a).into_iter().enumerate() {
            let mut carry = 0;
            for (j, right) in split(b).into_iter().enumerate() {
                let sum = u128::from(left) * u128::from(right) + u128::from(limbs[i + j]) + u128::from(carry);
                [limbs[i + j], carry] = split(sum);
            }
            limbs[i + 2] = carry;
        }
        Self(limbs)
    }

    /// `self + other`, which 256 bits hold.
    pub(crate) fn plus(self, other: Self) -> Self {
        let mut carry = false;
        Self(std::array::from_fn(|at| {
            let (sum, first) = self.0[at].overflowing_add(other.0[at]);
            let (sum, second) = sum.overflowing_add(u64::from(carry));
            carry = first || second;
            sum
        }))
    }

    /// `self - other`, where `other` is not greater.
    pub(crate) fn minus(self, other: Self) -> Self {
        let mut borrow = false;
        Self(std::array::from_fn(|at| {
            let (rest, first) = self.0[at].overflowing_sub(other.0[at]);
            let (rest, second) = rest.overflowing_sub(u64::from(borrow));
            borrow = first || second;
            rest
        }))
    }

    /// The value when 128 bits hold it.
    pub(crate) fn small(self) -> Option<u128> {
        let [low, high, 0, 0] = self.0 else { return None };
        Some(u128::from(high) << LIMB_BITS | u128::from(low))
    }

    /// The value without its last decimal digit, and the digit.
    pub(crate) fn divided_by_ten(self) -> (Self, u64) {
        let mut rest = 0;
        let mut limbs = self.0;
        for limb in limbs.iter_mut().rev() {
            let part = u128::from(rest) << LIMB_BITS | u128::from(*limb);
            ([*limb, _], [rest, _]) = (split(part / 10), split(part % 10));
        }
        (Self(limbs), rest)
    }

    /// The value halved `times` times, the first bit that this leaves out and whether any of the others is 1.
    pub(crate) fn halved(self, times: u32) -> (Self, bool, bool) {
        let Some(before) = times.checked_sub(1) else { return (self, false, false) };
        let is_set =
            |at: u32| self.0.get((at / LIMB_BITS) as usize).is_some_and(|limb| limb >> (at % LIMB_BITS) & 1 == 1);
        let is_more = (0..before.min(LIMB_BITS * 4)).any(is_set);
        let (limbs, bits) = ((times / LIMB_BITS) as usize, times % LIMB_BITS);
        let limb = |at: usize| u128::from(self.0.get(at).copied().unwrap_or_default());
        let kept = std::array::from_fn(|at| split((limb(at + limbs + 1) << LIMB_BITS | limb(at + limbs)) >> bits)[0]);
        (Self(kept), is_set(before), is_more)
    }
}

impl Ord for Wide {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }
}

impl PartialOrd for Wide {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
