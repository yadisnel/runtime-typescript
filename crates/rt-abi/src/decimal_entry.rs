//! The functions on `decimal` values that compiled code calls (FR-011, FR-013). A value travels as its two words, the
//! low one first.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::ptr::NonNull;

use crate::alloc::region;
use crate::decimal::Decimal;
use crate::decimal_math::{self as math, DecimalError, Rounding};
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_object::{self, bytes};
pub use crate::unwind::Words;
use crate::unwind::{FAILED, throwing};
use crate::wide::split;

/// The two words of `value`.
pub(crate) fn words(value: Decimal) -> Words {
    let [first, second] = split(value.to_bits());
    Words { first, second }
}

/// The value of two words that [`words`] made.
fn value(low: u64, high: u64) -> Decimal {
    let bits = u128::from(high) << u64::BITS | u128::from(low);
    Decimal::from_bits(bits).expect("rt: compiled code passed the words of no decimal")
}

fn mode(number: i32) -> Rounding {
    Rounding::ALL[usize::try_from(number).expect("rt: compiled code passed no rounding mode")]
}

fn decimal_error(failure: DecimalError) -> NonNull<u8> {
    match failure {
        DecimalError::Range => error(
            ErrorClass::Range,
            "ERR_DECIMAL_RANGE",
            "A decimal has up to 28 digits, and from 0 to 28 of them after the point",
        ),
        DecimalError::DivisionByZero => error(ErrorClass::Range, "ERR_DIV_ZERO", "Division by zero"),
        DecimalError::NotFinite => error(ErrorClass::Range, "ERR_NOT_FINITE", "The number has no value of decimal"),
        DecimalError::Syntax => error(ErrorClass::Syntax, "ERR_NUM_PARSE", "The text is not a number of decimal"),
    }
}

/// The words of a result, or the ones that say that its error is left to be thrown.
fn result(made: Result<Decimal, DecimalError>) -> Words {
    made.map_or_else(|failure| failed(decimal_error(failure)), words)
}

fn failed(error: NonNull<u8>) -> Words {
    thrown(error);
    FAILED
}

extern "C" fn decimal_add(a: u64, a_high: u64, b: u64, b_high: u64) -> Words {
    result(math::add(value(a, a_high), value(b, b_high)))
}

extern "C" fn decimal_multiply(a: u64, a_high: u64, b: u64, b_high: u64) -> Words {
    result(math::multiply(value(a, a_high), value(b, b_high)))
}

extern "C" fn decimal_divide(a: u64, a_high: u64, b: u64, b_high: u64, scale: i32, rounding: i32) -> Words {
    let scale = (scale >= 0).then_some(scale);
    result(math::divide(value(a, a_high), value(b, b_high), scale, mode(rounding)))
}

extern "C" fn decimal_remainder(a: u64, a_high: u64, b: u64, b_high: u64) -> Words {
    result(math::remainder(value(a, a_high), value(b, b_high)))
}

extern "C" fn decimal_round(a: u64, a_high: u64, scale: i32, rounding: i32) -> Words {
    result(math::round(value(a, a_high), scale, mode(rounding)))
}

extern "C" fn decimal_with_scale(a: u64, a_high: u64, scale: i32) -> Words {
    result(math::with_scale(value(a, a_high), scale))
}

extern "C" fn decimal_from_number(number: f64, scale: i32, rounding: i32) -> Words {
    result(math::from_number(number, scale, mode(rounding)))
}

unsafe extern "C" fn decimal_parse(text: *mut u8) -> Words {
    // SAFETY: the contract of `rt_decimal_parse`.
    result(math::parse(unsafe { bytes(object(text)) }))
}

extern "C" fn decimal_to_long(a: u64, a_high: u64, rounding: i32) -> Words {
    let Ok(long) = math::to_long(value(a, a_high), mode(rounding)) else {
        return failed(error(ErrorClass::Range, "ERR_INT_RANGE", "The decimal is out of the range of i64"));
    };
    Words { first: long.cast_unsigned(), second: 0 }
}

extern "C" fn decimal_to_string(a: u64, a_high: u64, to: u8) -> *mut u8 {
    or_throw(string_object::from_utf8(math::to_text(value(a, a_high)).as_bytes(), region(to)), string_error)
}

throwing! {
    /// `a + b`.
    pair fn rt_decimal_add(a: u64, a_high: u64, b: u64, b_high: u64) -> Words = decimal_add;
}
throwing! {
    /// `a × b`.
    pair fn rt_decimal_multiply(a: u64, a_high: u64, b: u64, b_high: u64) -> Words = decimal_multiply;
}
throwing! {
    /// `a / b` rounded to `scale` digits after the point, or with as many as fit when it is below 0.
    pair fn rt_decimal_divide(a: u64, a_high: u64, b: u64, b_high: u64, scale: i32, mode: i32) -> Words = decimal_divide;
}
throwing! {
    /// What `a / b` rounded towards zero leaves.
    pair fn rt_decimal_remainder(a: u64, a_high: u64, b: u64, b_high: u64) -> Words = decimal_remainder;
}
throwing! {
    /// `a` rounded to `scale` digits after the point.
    pair fn rt_decimal_round(a: u64, a_high: u64, scale: i32, mode: i32) -> Words = decimal_round;
}
throwing! {
    /// `a` with exactly `scale` digits after the point.
    pair fn rt_decimal_with_scale(a: u64, a_high: u64, scale: i32) -> Words = decimal_with_scale;
}
throwing! {
    /// The exact value of `number` rounded to `scale` digits after the point.
    pair fn rt_decimal_from_number(number: f64, scale: i32, mode: i32) -> Words = decimal_from_number;
}
throwing! {
    /// The value of a text.
    pair fn rt_decimal_parse(text: *mut u8) -> Words = decimal_parse;
}
throwing! {
    /// `a` rounded to an integer.
    pair fn rt_decimal_to_long(a: u64, a_high: u64, mode: i32) -> i64 = decimal_to_long;
}
throwing! {
    /// The text of `a`.
    fn rt_decimal_to_string(a: u64, a_high: u64, region: u8) -> *mut u8 = decimal_to_string;
}

/// The value of an integer.
///
/// # Panics
///
/// Never: an `i64` has 19 digits at most.
#[unsafe(no_mangle)]
pub extern "C" fn rt_decimal_from_long(integer: i64) -> Words {
    let made = Decimal::new(integer < 0, u128::from(integer.unsigned_abs()), 0);
    words(made.expect("an i64 has 19 digits at most"))
}

/// `-a`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_decimal_negate(a: u64, a_high: u64) -> Words {
    words(math::negated(value(a, a_high)))
}

/// The order of two values: −1, 0 or 1.
#[unsafe(no_mangle)]
pub extern "C" fn rt_decimal_compare(a: u64, a_high: u64, b: u64, b_high: u64) -> i32 {
    math::compare(value(a, a_high), value(b, b_high)) as i32
}

/// How many digits `a` has after the point.
#[unsafe(no_mangle)]
pub extern "C" fn rt_decimal_scale(a: u64, a_high: u64) -> i32 {
    value(a, a_high).scale().cast_signed()
}

/// The number nearest to `a`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_decimal_to_number(a: u64, a_high: u64) -> f64 {
    math::to_number(value(a, a_high))
}

pub(crate) fn decimal_entry_points() -> [EntryPoint; 15] {
    named![
        rt_decimal_add,
        rt_decimal_compare,
        rt_decimal_divide,
        rt_decimal_from_long,
        rt_decimal_from_number,
        rt_decimal_multiply,
        rt_decimal_negate,
        rt_decimal_parse,
        rt_decimal_remainder,
        rt_decimal_round,
        rt_decimal_scale,
        rt_decimal_to_long,
        rt_decimal_to_number,
        rt_decimal_to_string,
        rt_decimal_with_scale
    ]
}
