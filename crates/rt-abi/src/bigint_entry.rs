//! The functions on `bigint` values that compiled code calls (FR-011).
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::ptr::NonNull;

use crate::alloc::{allocate, region};
use crate::bigint::{self, BigIntError, BinaryOp, UnaryOp};
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// The error of a `bigint` operation.
fn bigint_error(failure: BigIntError, size: usize) -> NonNull<u8> {
    if failure == BigIntError::OutOfMemory {
        return memory_error(rt_gc::OutOfMemory { size });
    }
    let class = if failure == BigIntError::NotDigits { ErrorClass::Syntax } else { ErrorClass::Range };
    error(class, failure.code(), &failure.to_string())
}

/// Runs an operation with memory of the region `to`; the result, or 0 with its error left to be thrown.
fn bigint_result(
    to: u8,
    run: impl FnOnce(&mut dyn FnMut(usize) -> Option<NonNull<u8>>) -> Result<u64, BigIntError>,
) -> u64 {
    let mut asked = 0;
    let result = run(&mut |size| {
        asked = size;
        allocate(rt_gc::object::kind::BIGINT, size, region(to)).ok()
    });
    result.unwrap_or_else(|failure| {
        thrown(bigint_error(failure, asked));
        0
    })
}

unsafe extern "C" fn bigint_binary(op: u32, a: u64, b: u64, to: u8) -> u64 {
    let op = BinaryOp::ALL[op as usize];
    // SAFETY: the contract of `rt_bigint_binary`; the operands are read before the result is allocated.
    bigint_result(to, |alloc| unsafe { bigint::binary(op, a, b, alloc) })
}

unsafe extern "C" fn bigint_unary(op: u32, bits: u64, a: u64, to: u8) -> u64 {
    let op = [UnaryOp::Neg, UnaryOp::Not, UnaryOp::AsIntN(bits), UnaryOp::AsUintN(bits)][op as usize];
    // SAFETY: the contract of `rt_bigint_unary`; the operand is read before the result is allocated.
    bigint_result(to, |alloc| unsafe { bigint::unary(op, a, alloc) })
}

extern "C" fn bigint_from_number(number: f64, to: u8) -> u64 {
    // SAFETY: `allocate` gives memory of its own.
    bigint_result(to, |alloc| unsafe { bigint::from_number(number, alloc) })
}

unsafe extern "C" fn bigint_from_string(text: *mut u8, to: u8) -> u64 {
    // SAFETY: the contract of `rt_bigint_from_string`; the text is read before the result is allocated.
    bigint_result(to, |alloc| unsafe {
        // A lone surrogate is no digit.
        std::str::from_utf8(bytes(object(text)))
            .map_or(Err(BigIntError::NotDigits), |text| bigint::from_text(text, alloc))
    })
}

unsafe extern "C" fn bigint_to_string(a: u64, radix: u32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bigint_to_string`.
    match unsafe { bigint::to_string(a, radix) } {
        Ok(text) => or_throw(string_object::from_utf8(text.as_bytes(), region(to)), string_error),
        Err(failure) => thrown(bigint_error(failure, 0)),
    }
}

throwing! {
    /// `a op b` on `bigint` values, with the operator numbers of [`BinaryOp`].
    fn rt_bigint_binary(op: u32, a: u64, b: u64, region: u8) -> u64 = bigint_binary;
}
throwing! {
    /// `-a` (0), `~a` (1), `BigInt.asIntN(bits, a)` (2) or `BigInt.asUintN(bits, a)` (3).
    fn rt_bigint_unary(op: u32, bits: u64, a: u64, region: u8) -> u64 = bigint_unary;
}
throwing! {
    /// `BigInt(number)`.
    fn rt_bigint_from_number(number: f64, region: u8) -> u64 = bigint_from_number;
}
throwing! {
    /// `BigInt(text)`.
    fn rt_bigint_from_string(text: *mut u8, region: u8) -> u64 = bigint_from_string;
}
throwing! {
    /// `a.toString(radix)`.
    fn rt_bigint_to_string(a: u64, radix: u32, region: u8) -> *mut u8 = bigint_to_string;
}

/// The order of two `bigint` values: −1, 0 or 1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_compare(a: u64, b: u64) -> i32 {
    // SAFETY: the contract of this function.
    unsafe { bigint::compare(a, b) as i32 }
}

/// The order of a `bigint` and a number: −1, 0 or 1, and a `NaN` when the number is one.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_compare_number(a: u64, number: f64) -> f64 {
    // SAFETY: the contract of this function.
    unsafe { bigint::compare_number(a, number) }.map_or(f64::NAN, |order| f64::from(order as i8))
}

/// The order of a `bigint` and the integer that a string is: −1, 0 or 1, and a `NaN` when it is none.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_compare_string(a: u64, text: *mut u8) -> f64 {
    // SAFETY: the contract of this function.
    let order = unsafe {
        // A lone surrogate is no digit.
        std::str::from_utf8(bytes(object(text))).ok().and_then(|text| bigint::compare_text(a, text))
    };
    order.map_or(f64::NAN, |order| f64::from(order as i8))
}

/// `Number(a)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_to_number(a: u64) -> f64 {
    // SAFETY: the contract of this function.
    unsafe { bigint::to_number(a) }
}

/// The low 64 bits of `a` in two's complement.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_low(a: u64) -> i64 {
    // SAFETY: the contract of this function.
    unsafe { bigint::read(a) }.as_i64_wrapping()
}

pub(crate) fn bigint_entry_points() -> [EntryPoint; 10] {
    named![
        rt_bigint_binary,
        rt_bigint_unary,
        rt_bigint_compare,
        rt_bigint_compare_number,
        rt_bigint_compare_string,
        rt_bigint_from_number,
        rt_bigint_from_string,
        rt_bigint_low,
        rt_bigint_to_number,
        rt_bigint_to_string
    ]
}
