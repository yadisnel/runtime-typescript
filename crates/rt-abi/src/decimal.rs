//! The representation of `decimal` (FR-013): 128 bits with a coefficient of 96 bits, a sign and a scale of 0 to 28.
//! The arithmetic is in 022.

/// The largest scale.
pub const MAX_SCALE: u32 = 28;
/// The bits of the coefficient.
const COEFFICIENT_BITS: u32 = 96;
const COEFFICIENT_MASK: u128 = (1 << COEFFICIENT_BITS) - 1;
const SIGN: u128 = 1 << COEFFICIENT_BITS;
const SCALE_SHIFT: u32 = COEFFICIENT_BITS + 1;
/// The coefficients of 28 decimal digits.
const COEFFICIENT_END: u128 = 10_u128.pow(MAX_SCALE);

/// A `decimal`: `±coefficient × 10^−scale`. The default one is 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct Decimal(u128);

impl Decimal {
    /// The value `±coefficient × 10^−scale`, or `None` when the coefficient has more than 28 digits or the scale is
    /// over [`MAX_SCALE`]. Zero has no sign.
    #[must_use]
    pub const fn new(negative: bool, coefficient: u128, scale: u32) -> Option<Self> {
        if coefficient >= COEFFICIENT_END || scale > MAX_SCALE {
            return None;
        }
        let sign = if negative && coefficient != 0 { SIGN } else { 0 };
        Some(Self(coefficient | sign | (scale as u128) << SCALE_SHIFT))
    }

    /// The value of `bits`, or `None` when they are not those of a `decimal`.
    #[must_use]
    pub const fn from_bits(bits: u128) -> Option<Self> {
        let value = Self(bits);
        match Self::new(value.is_negative(), value.coefficient(), value.scale()) {
            Some(same) if same.0 == bits => Some(same),
            _ => None,
        }
    }

    /// The 128 bits: the coefficient, the sign, 5 bits of scale and 26 zeros, from the least significant up.
    #[must_use]
    pub const fn to_bits(self) -> u128 {
        self.0
    }

    /// The digits without the point.
    #[must_use]
    pub const fn coefficient(self) -> u128 {
        self.0 & COEFFICIENT_MASK
    }

    /// The digits after the point.
    #[must_use]
    pub const fn scale(self) -> u32 {
        // 31 bits are left, so the cast loses nothing.
        (self.0 >> SCALE_SHIFT) as u32
    }

    /// Whether the value is below zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 & SIGN != 0
    }
}
