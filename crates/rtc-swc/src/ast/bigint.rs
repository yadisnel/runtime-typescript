//! The value of a `bigint` literal, in place of `num_bigint::BigInt` (006 research R4): the `BigInt` of `rt-jsnum`,
//! with the `Debug` text of `num-bigint`, its decimal digits.

use std::fmt;

use rt_jsnum::bigint::BigInt;

/// An arbitrary-precision integer.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BigIntValue(BigInt);

impl BigIntValue {
    /// The value of the digits in `bytes`, in base `radix`, read as `num_bigint::BigInt::parse_bytes` reads them: an
    /// optional sign, then digits where every `_` but a leading one is skipped; `None` for anything else.
    pub fn parse_bytes(bytes: &[u8], radix: u32) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (
                false,
                text.strip_prefix('+')
                    .filter(|rest| !rest.starts_with('+'))
                    .unwrap_or(text),
            ),
        };
        if digits.starts_with('_') {
            return None;
        }
        let digits: String = digits.chars().filter(|&c| c != '_').collect();
        let value = BigInt::parse_radix(&digits, radix)?;
        Some(BigIntValue(if negative { value.neg() } else { value }))
    }

    /// Whether the value is below zero.
    pub(crate) fn is_negative(&self) -> bool {
        self.0.is_neg()
    }

    /// The digits in base `radix`, with a `-` when negative, as `num_bigint::BigInt::to_str_radix` writes them.
    pub(crate) fn to_str_radix(&self, radix: u32) -> String {
        self.0.to_string_radix(radix)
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

impl From<i64> for BigIntValue {
    fn from(v: i64) -> Self {
        BigIntValue(BigInt::from_i64(v))
    }
}
