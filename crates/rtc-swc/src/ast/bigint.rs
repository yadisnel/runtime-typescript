//! The value of a `bigint` literal, in place of `num_bigint::BigInt` (006 research R4): the `BigInt` of `rt-jsnum`,
//! with the `Debug` text of `num-bigint`, its decimal digits.

use std::fmt;

use rt_jsnum::bigint::BigInt;

/// An arbitrary-precision integer.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct BigIntValue(BigInt);

impl BigIntValue {
    /// The value of the digits in `bytes`, in base `radix`, or `None` when one is not a digit of that base.
    pub fn parse_bytes(bytes: &[u8], radix: u32) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        BigInt::parse_radix(text, radix).map(BigIntValue)
    }

    /// The integer.
    pub fn as_bigint(&self) -> &BigInt {
        &self.0
    }
}

impl std::ops::Neg for BigIntValue {
    type Output = BigIntValue;

    fn neg(self) -> BigIntValue {
        BigIntValue(self.0.neg())
    }
}

impl fmt::Display for BigIntValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.to_string(), f)
    }
}

impl fmt::Debug for BigIntValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
