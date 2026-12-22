//! The operators on numbers that no machine instruction computes (FR-011): `%`, `**` and the `ToInt32` of a number
//! outside the range of an `i64`.

use std::ptr::NonNull;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::num_format::{self, RangeError};
use crate::num_parse;
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// `a % b`: the remainder with the sign of `a`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_remainder(a: f64, b: f64) -> f64 {
    a % b
}

/// `a ** b`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_power(a: f64, b: f64) -> f64 {
    rt_jsnum::number::power(a, b)
}

/// `value | 0`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_to_int32(value: f64) -> i32 {
    rt_jsnum::number::to_int32(value)
}

/// The text of a number, or null with the error of its digits left to be thrown.
fn formatted(text: Result<String, RangeError>, to: u8) -> *mut u8 {
    match text {
        Ok(text) => or_throw(string_object::from_utf8(text.as_bytes(), region(to)), string_error),
        Err(failure) => thrown(error(ErrorClass::Range, "ERR_DIGITS", &failure.0)),
    }
}

/// The count of digits compiled code passed; `None` for −1.
fn count(digits: i32) -> Option<u32> {
    u32::try_from(digits).ok()
}

extern "C" fn to_exponential(value: f64, digits: i32, to: u8) -> *mut u8 {
    formatted(num_format::to_exponential(value, count(digits)), to)
}

extern "C" fn to_fixed(value: f64, digits: i32, to: u8) -> *mut u8 {
    formatted(num_format::to_fixed(value, count(digits).unwrap_or(u32::MAX)), to)
}

extern "C" fn to_precision(value: f64, precision: i32, to: u8) -> *mut u8 {
    formatted(num_format::to_precision(value, Some(count(precision).unwrap_or(0))), to)
}

throwing! {
    /// `value.toExponential(digits)`, with as few digits as tell the number apart for −1.
    fn rt_number_to_exponential(value: f64, digits: i32, region: u8) -> *mut u8 = to_exponential;
}
throwing! {
    /// `value.toFixed(digits)`.
    fn rt_number_to_fixed(value: f64, digits: i32, region: u8) -> *mut u8 = to_fixed;
}
throwing! {
    /// `value.toPrecision(precision)`.
    fn rt_number_to_precision(value: f64, precision: i32, region: u8) -> *mut u8 = to_precision;
}

/// The text of a string, up to its first lone surrogate, which is no part of a number.
///
/// # Safety
///
/// `s` is a live string, which the caller's frame keeps alive.
unsafe fn text<'a>(s: *mut u8) -> &'a str {
    let object: NonNull<u8> = object(s);
    // SAFETY: the caller's contract.
    let bytes = unsafe { bytes(object) };
    let valid = std::str::from_utf8(bytes).map_or_else(|failure| failure.valid_up_to(), str::len);
    std::str::from_utf8(&bytes[..valid]).unwrap_or_default()
}

/// `parseFloat(s)`.
///
/// # Safety
///
/// `s` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_number_parse_float(s: *mut u8) -> f64 {
    // SAFETY: the contract of this function.
    num_parse::parse_float(unsafe { text(s) })
}

/// `parseInt(s, radix)`, with a radix of 0 when the text says it.
///
/// # Safety
///
/// `s` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_number_parse_int(s: *mut u8, radix: i32) -> f64 {
    // SAFETY: the contract of this function.
    num_parse::parse_int(unsafe { text(s) }, radix)
}

/// The functions of this module.
pub(crate) fn number_entry_points() -> [EntryPoint; 8] {
    named![
        rt_number_parse_float,
        rt_number_parse_int,
        rt_number_power,
        rt_number_remainder,
        rt_number_to_exponential,
        rt_number_to_fixed,
        rt_number_to_int32,
        rt_number_to_precision
    ]
}
