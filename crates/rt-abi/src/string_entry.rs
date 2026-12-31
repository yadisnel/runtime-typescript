//! The entry points of the string methods (`contracts/api-rt-abi.md`).
//!
//! # Safety
//!
//! As in [`entry`](crate::entry): compiled code upholds the contract of every function here.

use std::ptr::NonNull;

use rt_jsnum::number::Short;

use crate::alloc::region;
use crate::entry::{DONE, EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::string_methods::{self as methods, Str};
use crate::string_object::MakeError;
use crate::unwind::throwing;

/// The string compiled code passed at `pointer`.
///
/// # Safety
///
/// `pointer` is a live string, which the caller's frame keeps alive.
unsafe fn string<'a>(pointer: *mut u8) -> Str<'a> {
    // SAFETY: the caller's contract.
    unsafe { Str::new(object(pointer)) }
}

/// The string made, or null with its error left to be thrown.
fn made(result: Result<NonNull<u8>, MakeError>) -> *mut u8 {
    or_throw(result, string_error)
}

/// A position in a string as compiled code gets it, or −1.
fn position(found: Option<usize>) -> i64 {
    found.and_then(|at| i64::try_from(at).ok()).unwrap_or(-1)
}

/// A byte offset that compiled code got from one of these functions.
fn offset(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative offset")
}

/// `s.length`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_length(s: *mut u8) -> i64 {
    // SAFETY: the contract of this function.
    i64::from(unsafe { string(s) }.length())
}

/// `a === b`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_equals(a: *mut u8, b: *mut u8) -> u8 {
    // SAFETY: the contract of this function.
    u8::from(a == b || unsafe { string(a).bytes() == string(b).bytes() })
}

/// The byte offset after the code point at `offset`, or −1 at the end of the string.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_next(s: *mut u8, at: i64) -> i64 {
    // SAFETY: the contract of this function.
    position(unsafe { string(s) }.next(offset(at)))
}

/// `s.charCodeAt(index)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_char_code_at(s: *mut u8, index: i64) -> f64 {
    // SAFETY: the contract of this function.
    unsafe { string(s) }.unit(index).map_or(f64::NAN, f64::from)
}

/// `s.codePointAt(index)`, or −1 outside the string.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_code_point_at(s: *mut u8, index: i64) -> i32 {
    // SAFETY: the contract of this function.
    let point = unsafe { string(s) }.code_point_at(index);
    point.and_then(|point| i32::try_from(point).ok()).unwrap_or(-1)
}

/// `s.indexOf(search, from)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_index_of(s: *mut u8, search: *mut u8, from: i64) -> i64 {
    // SAFETY: the contract of this function.
    position(unsafe { string(s).index_of(string(search), from) })
}

/// `s.lastIndexOf(search, from)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_last_index_of(s: *mut u8, search: *mut u8, from: i64) -> i64 {
    // SAFETY: the contract of this function.
    position(unsafe { string(s).last_index_of(string(search), from) })
}

/// `s.startsWith(search, position)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_starts_with(s: *mut u8, search: *mut u8, position: i64) -> u8 {
    // SAFETY: the contract of this function.
    u8::from(unsafe { string(s).starts_with(string(search), position) })
}

/// `s.endsWith(search, end)`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_ends_with(s: *mut u8, search: *mut u8, end: i64) -> u8 {
    // SAFETY: the contract of this function.
    u8::from(unsafe { string(s).ends_with(string(search), end) })
}

/// `s.isWellFormed()`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_is_well_formed(s: *mut u8) -> u8 {
    // SAFETY: the contract of this function.
    u8::from(unsafe { string(s) }.is_well_formed())
}

unsafe extern "C" fn symbol(s: *mut u8, at: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_symbol`.
    made(unsafe { string(s) }.symbol(offset(at), region(to)))
}

unsafe extern "C" fn char_at(s: *mut u8, index: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_char_at`.
    made(unsafe { string(s) }.char_at(index, region(to)))
}

extern "C" fn from_code_point(point: i32, to: u8) -> *mut u8 {
    methods::from_code_point(point, region(to)).map_or_else(
        || thrown(error(ErrorClass::Range, "ERR_CODE_POINT", &format!("{point} is not a code point"))),
        made,
    )
}

unsafe extern "C" fn slice(s: *mut u8, start: i64, end: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_slice`.
    made(unsafe { string(s) }.slice(start, end, region(to)))
}

unsafe extern "C" fn substring(s: *mut u8, start: i64, end: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_substring`.
    made(unsafe { string(s) }.substring(start, end, region(to)))
}

unsafe extern "C" fn repeat(s: *mut u8, count: i64, to: u8) -> *mut u8 {
    let Some(count) = u64::try_from(count).ok().filter(|_| count != i64::MAX) else {
        let message = "The count of a repeat is negative or infinite";
        return thrown(error(ErrorClass::Range, "ERR_REPEAT_COUNT", message));
    };
    // SAFETY: the contract of `rt_string_repeat`.
    made(unsafe { string(s) }.repeat(count, region(to)))
}

unsafe extern "C" fn pad(s: *mut u8, length: i64, fill: *mut u8, at_end: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_pad`.
    made(unsafe { string(s).pad(length, string(fill), at_end != 0, region(to)) })
}

unsafe extern "C" fn trim(s: *mut u8, sides: u32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_trim`.
    made(unsafe { string(s) }.trim(sides, region(to)))
}

unsafe extern "C" fn replace(s: *mut u8, search: *mut u8, replacement: *mut u8, all: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_replace`.
    made(unsafe { string(s).replace(string(search), string(replacement), all != 0, region(to)) })
}

unsafe extern "C" fn split(s: *mut u8, separator: *mut u8, limit: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_split`.
    made(unsafe { string(s).split(string(separator), limit, region(to)) })
}

unsafe extern "C" fn join(array: *mut u8, separator: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_join`.
    made(unsafe { methods::join(object(array), object(separator), region(to)) })
}

unsafe extern "C" fn to_lower_case(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_to_lower_case`.
    made(unsafe { string(s) }.to_case(false, region(to)))
}

unsafe extern "C" fn to_upper_case(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_to_upper_case`.
    made(unsafe { string(s) }.to_case(true, region(to)))
}

unsafe extern "C" fn to_well_formed(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_to_well_formed`.
    made(unsafe { string(s) }.to_well_formed(region(to)))
}

extern "C" fn buffer_new(to: u8) -> *mut u8 {
    or_throw(methods::new_buffer(region(to)), memory_error)
}

unsafe extern "C" fn buffer_append(buffer: *mut u8, s: *mut u8) -> usize {
    // SAFETY: the contract of `rt_string_buffer_append`.
    match unsafe { methods::append(object(buffer), object(s)) } {
        Ok(()) => DONE,
        Err(failure) => thrown(string_error(failure)).addr(),
    }
}

unsafe extern "C" fn buffer_finish(buffer: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_buffer_finish`.
    made(unsafe { methods::finish(object(buffer), region(to)) })
}

unsafe extern "C" fn build(held: *mut u8, s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_build`.
    made(unsafe { methods::build(object(held), object(s), region(to)) })
}

unsafe extern "C" fn built(held: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_string_built`.
    made(unsafe { methods::built(object(held), region(to)) })
}

extern "C" fn integer_to_string(value: i64, to: u8) -> *mut u8 {
    or_throw(methods::new_number(&Short::integer(value < 0, value.unsigned_abs()), region(to)), memory_error)
}

extern "C" fn unsigned_to_string(value: u64, to: u8) -> *mut u8 {
    or_throw(methods::new_number(&Short::integer(false, value), region(to)), memory_error)
}

throwing! {
    /// The string of the code point at a byte offset.
    fn rt_string_symbol(s: *mut u8, offset: i64, region: u8) -> *mut u8 = symbol;
}
throwing! {
    /// `s.charAt(index)`.
    fn rt_string_char_at(s: *mut u8, index: i64, region: u8) -> *mut u8 = char_at;
}
throwing! {
    /// `String.fromCodePoint(point)`.
    fn rt_string_from_code_point(point: i32, region: u8) -> *mut u8 = from_code_point;
}
throwing! {
    /// `s.slice(start, end)`.
    fn rt_string_slice(s: *mut u8, start: i64, end: i64, region: u8) -> *mut u8 = slice;
}
throwing! {
    /// `s.substring(start, end)`.
    fn rt_string_substring(s: *mut u8, start: i64, end: i64, region: u8) -> *mut u8 = substring;
}
throwing! {
    /// `s.repeat(count)`.
    fn rt_string_repeat(s: *mut u8, count: i64, region: u8) -> *mut u8 = repeat;
}
throwing! {
    /// `s.padStart(length, fill)`, or `s.padEnd(length, fill)` with `at_end`.
    fn rt_string_pad(s: *mut u8, length: i64, fill: *mut u8, at_end: u8, region: u8) -> *mut u8 = pad;
}
throwing! {
    /// `s.trimStart()` (1), `s.trimEnd()` (2) or `s.trim()` (3).
    fn rt_string_trim(s: *mut u8, sides: u32, region: u8) -> *mut u8 = trim;
}
throwing! {
    /// `s.replace(search, replacement)`, or `s.replaceAll(search, replacement)` with `all`.
    fn rt_string_replace(s: *mut u8, search: *mut u8, replacement: *mut u8, all: u8, region: u8) -> *mut u8 = replace;
}
throwing! {
    /// `s.split(separator, limit)`.
    fn rt_string_split(s: *mut u8, separator: *mut u8, limit: i64, region: u8) -> *mut u8 = split;
}
throwing! {
    /// `array.join(separator)` of an array of strings.
    fn rt_string_join(array: *mut u8, separator: *mut u8, region: u8) -> *mut u8 = join;
}
throwing! {
    /// `s.toLowerCase()`.
    fn rt_string_to_lower_case(s: *mut u8, region: u8) -> *mut u8 = to_lower_case;
}
throwing! {
    /// `s.toUpperCase()`.
    fn rt_string_to_upper_case(s: *mut u8, region: u8) -> *mut u8 = to_upper_case;
}
throwing! {
    /// `s.toWellFormed()`.
    fn rt_string_to_well_formed(s: *mut u8, region: u8) -> *mut u8 = to_well_formed;
}
throwing! {
    /// An empty append buffer.
    fn rt_string_buffer_new(region: u8) -> *mut u8 = buffer_new;
}
throwing! {
    /// Adds a string to an append buffer.
    fn rt_string_buffer_append(buffer: *mut u8, s: *mut u8) -> () = buffer_append;
}
throwing! {
    /// The string with the text of an append buffer.
    fn rt_string_buffer_finish(buffer: *mut u8, region: u8) -> *mut u8 = buffer_finish;
}
throwing! {
    /// Adds a string to what a loop builds.
    fn rt_string_build(held: *mut u8, s: *mut u8, region: u8) -> *mut u8 = build;
}
throwing! {
    /// The string of what a loop built.
    fn rt_string_built(held: *mut u8, region: u8) -> *mut u8 = built;
}
throwing! {
    /// The decimal digits of a signed integer.
    fn rt_integer_to_string(value: i64, region: u8) -> *mut u8 = integer_to_string;
}
throwing! {
    /// The decimal digits of a `u64`.
    fn rt_unsigned_to_string(value: u64, region: u8) -> *mut u8 = unsigned_to_string;
}

/// The entry points of this module.
pub(crate) fn string_entry_points() -> [EntryPoint; 31] {
    named![
        rt_integer_to_string,
        rt_string_buffer_append,
        rt_string_buffer_finish,
        rt_string_buffer_new,
        rt_string_build,
        rt_string_built,
        rt_string_char_at,
        rt_string_char_code_at,
        rt_string_code_point_at,
        rt_string_ends_with,
        rt_string_equals,
        rt_string_from_code_point,
        rt_string_index_of,
        rt_string_is_well_formed,
        rt_string_join,
        rt_string_last_index_of,
        rt_string_length,
        rt_string_next,
        rt_string_pad,
        rt_string_repeat,
        rt_string_replace,
        rt_string_slice,
        rt_string_split,
        rt_string_starts_with,
        rt_string_substring,
        rt_string_symbol,
        rt_string_to_lower_case,
        rt_string_to_upper_case,
        rt_string_to_well_formed,
        rt_string_trim,
        rt_unsigned_to_string
    ]
}
