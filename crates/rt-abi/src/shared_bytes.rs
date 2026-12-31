//! The entry points of `rt:bytes`: arrays of `u8` whose places compiled code has checked.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_gc::header::Flags;
use rt_gc::object::header;

use crate::alloc::region;
use crate::byte_search::{index_of, index_of_byte, same};
use crate::bytes::bytes_of;
use crate::entry::{DONE, EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string::FLAG_LONE_SURROGATES;
use crate::string_object::{self, fields};
use crate::unwind::throwing;

/// U+FFFD, which takes the bytes of a lone surrogate.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

/// A place that compiled code checked.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

/// The bytes from `start` to `end`.
///
/// # Safety
///
/// `bytes` is a live array of `u8` that nothing writes while the slice is in use.
unsafe fn part<'a>(bytes: *mut u8, start: i64, end: i64) -> &'a [u8] {
    // SAFETY: the caller's contract.
    unsafe { &bytes_of(object(bytes))[place(start)..place(end)] }
}

/// A place as compiled code takes it, or −1.
fn found(at: Option<usize>) -> i64 {
    at.and_then(|at| i64::try_from(at).ok()).unwrap_or(-1)
}

/// The order of some bytes and others: −1, 0 or 1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_compare(
    bytes: *mut u8,
    start: i64,
    end: i64,
    other: *mut u8,
    from: i64,
    to: i64,
) -> i32 {
    // SAFETY: the contract of this function.
    unsafe { part(bytes, start, end).cmp(part(other, from, to)) as i32 }
}

/// The place in `bytes` of the bytes of `other`, looked for from `start` to `end`, or −1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_index_of(
    bytes: *mut u8,
    start: i64,
    end: i64,
    other: *mut u8,
    from: i64,
    to: i64,
) -> i64 {
    // SAFETY: the contract of this function.
    let at = unsafe { index_of(part(bytes, start, end), part(other, from, to)) };
    found(at.map(|at| at + place(start)))
}

/// The same for one byte.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_index_of_byte(bytes: *mut u8, start: i64, end: i64, byte: u8) -> i64 {
    // SAFETY: the contract of this function.
    let at = index_of_byte(unsafe { part(bytes, start, end) }, byte);
    found(at.map(|at| at + place(start)))
}

/// Whether `length` bytes are the same, in a time that depends only on how many they are.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_same(bytes: *mut u8, start: i64, other: *mut u8, from: i64, length: i64) -> u8 {
    // SAFETY: the contract of this function.
    u8::from(unsafe { same(part(bytes, start, start + length), part(other, from, from + length)) })
}

unsafe extern "C" fn bytes_to_text(bytes: *mut u8, start: i64, end: i64, fatal: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bytes_to_text`.
    let data = unsafe { part(bytes, start, end) };
    let made = if fatal == 0 && std::str::from_utf8(data).is_err() {
        // What is not UTF-8 is copied outside the heap with U+FFFD in its place.
        string_object::from_utf8(String::from_utf8_lossy(data).as_bytes(), region(to))
    } else {
        string_object::from_utf8(data, region(to))
    };
    or_throw(made, string_error)
}

throwing! {
    /// The text of the UTF-8 bytes from `start` to `end`, with U+FFFD for each wrong sequence, or an error when `fatal`.
    fn rt_bytes_to_text(bytes: *mut u8, start: i64, end: i64, fatal: u8, region: u8) -> *mut u8 = bytes_to_text;
}

/// How many bytes a text has in UTF-8. A lone surrogate has those of U+FFFD.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_in_text(text: *mut u8) -> i64 {
    // SAFETY: the contract of this function: a live string.
    i64::from(unsafe { fields(object(text)) }.byte_length)
}

/// Writes at the byte `at` the UTF-8 of a text, with U+FFFD for each lone surrogate.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_put_text(bytes: *mut u8, at: i64, text: *mut u8) {
    // SAFETY: the contract of this function: a live array and a live string.
    let (out, text, flags) = unsafe {
        let text = object(text);
        (bytes_of(object(bytes)), string_object::bytes(text), fields(text).flags)
    };
    let out = &mut out[place(at)..place(at) + text.len()];
    out.copy_from_slice(text);
    if flags & FLAG_LONE_SURROGATES == 0 {
        return;
    }
    // These two bytes start a surrogate and nothing else.
    let is_lone = |from: usize| matches!(text[from..], [0xED, 0xA0..=0xBF, ..]);
    for from in (0..text.len()).filter(|from| is_lone(*from)) {
        out[from..from + REPLACEMENT.len()].copy_from_slice(&REPLACEMENT);
    }
}

unsafe extern "C" fn bytes_check(bytes: *mut u8) -> usize {
    // SAFETY: the contract of `rt_bytes_check`.
    if !unsafe { header(object(bytes)) }.has(Flags::FROZEN) {
        return DONE;
    }
    let message = "The bytes are those of a Bytes, which nobody may write";
    thrown(error(ErrorClass::Type, "ERR_VIEW_MUTATED", message)).addr()
}

throwing! {
    /// Checks that `rt_object_freeze` has not marked the array `bytes`.
    fn rt_bytes_check(bytes: *mut u8) -> () = bytes_check;
}

/// The functions of this module.
pub(crate) fn shared_bytes_entry_points() -> [EntryPoint; 8] {
    named![
        rt_bytes_check,
        rt_bytes_compare,
        rt_bytes_in_text,
        rt_bytes_index_of,
        rt_bytes_index_of_byte,
        rt_bytes_put_text,
        rt_bytes_same,
        rt_bytes_to_text
    ]
}
