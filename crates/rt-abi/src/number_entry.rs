//! The operators on numbers that no machine instruction computes (FR-011): `%`, `**` and the `ToInt32` of a number
//! outside the range of an `i64`.

use crate::entry::{EntryPoint, named};

/// `a % b`: the remainder with the sign of `a`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_remainder(a: f64, b: f64) -> f64 {
    a % b
}

/// `a ** b`. ECMAScript differs from the C library for a base of 1 or −1: an exponent that is a NaN or an infinity
/// gives a NaN.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_power(a: f64, b: f64) -> f64 {
    if b.is_nan() || (b.is_infinite() && a.abs().to_bits() == 1.0_f64.to_bits()) { f64::NAN } else { a.powf(b) }
}

/// `value | 0`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_to_int32(value: f64) -> i32 {
    rt_jsnum::number::to_int32(value)
}

/// The functions of this module.
pub(crate) fn number_entry_points() -> [EntryPoint; 3] {
    named![rt_number_remainder, rt_number_power, rt_number_to_int32]
}
