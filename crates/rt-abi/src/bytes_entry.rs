//! The entry points over the bytes of an `ArrayBuffer` (019 FR-013): an array of `u8` that the caller keeps alive and
//! whose places it checks.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_std_encoding::{LastChunk, Progress, base64, hex, into};

use crate::alloc::{allocate, region};
use crate::bigint::{read, write};
use crate::bytes::{self, Element, bytes_of, room_of};
use crate::entry::{DONE, EntryPoint, named, object, or_throw, thrown};
use crate::fail::{memory_error, string_error};
use crate::string_object;
use crate::unwind::throwing;

/// A place or a count that compiled code checked.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

/// Changes how many bytes `bytes` has in use, up to its capacity. The new ones are zero.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_resize(bytes: *mut u8, length: i64) {
    // SAFETY: the contract of this function.
    unsafe { bytes::resize(object(bytes), length) };
}

unsafe extern "C" fn bytes_take(to: *mut u8, from: *mut u8) -> usize {
    // SAFETY: the contract of `rt_bytes_take`.
    match unsafe { bytes::take(object(to), object(from)) } {
        Ok(()) => DONE,
        Err(failure) => thrown(memory_error(failure)).addr(),
    }
}

throwing! {
    /// Gives the bytes of `from` to `to`, which has none.
    fn rt_bytes_take(to: *mut u8, from: *mut u8) -> () = bytes_take;
}

/// Copies `length` bytes of `from`, those from `start` on, to the byte `at` of `to`, which can be the same array.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_copy(to: *mut u8, at: i64, from: *mut u8, start: i64, length: i64) {
    let (at, start, length) = (place(at), place(start), place(length));
    // SAFETY: the contract of this function; two arrays never share their elements.
    unsafe {
        if to == from {
            bytes_of(object(to)).copy_within(start..start + length, at);
        } else {
            bytes_of(object(to))[at..at + length].copy_from_slice(&bytes_of(object(from))[start..start + length]);
        }
    }
}

/// Orders the elements from the byte `start` to the byte `end`: the lowest first, -0 before 0 and every NaN at the end.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_sort(bytes: *mut u8, element: u32, start: i64, end: i64) {
    // SAFETY: the contract of this function.
    let bytes = unsafe { bytes_of(object(bytes)) };
    bytes::sort(&mut bytes[place(start)..place(end)], Element::ALL[element as usize]);
}

/// The number at the byte `at`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_get_number(bytes: *mut u8, element: u32, at: i64, little: u8) -> f64 {
    // SAFETY: the contract of this function.
    let bytes = unsafe { bytes_of(object(bytes)) };
    bytes::number_at(bytes, Element::ALL[element as usize], place(at), little != 0)
}

/// Writes a number at the byte `at`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_set_number(bytes: *mut u8, element: u32, at: i64, value: f64, little: u8) {
    // SAFETY: the contract of this function.
    let bytes = unsafe { bytes_of(object(bytes)) };
    bytes::set_number_at(bytes, Element::ALL[element as usize], place(at), value, little != 0);
}

unsafe extern "C" fn bytes_get_bigint(bytes: *mut u8, element: u32, at: i64, little: u8, to: u8) -> u64 {
    // SAFETY: the contract of `rt_bytes_get_bigint`; the bytes are read before the result is allocated.
    let bits = bytes::long_at(unsafe { bytes_of(object(bytes)) }, place(at), little != 0);
    let value = if Element::ALL[element as usize] == Element::BigInt64 {
        rt_jsnum::bigint::BigInt::from_i64(bits.cast_signed())
    } else {
        rt_jsnum::bigint::BigInt::from_u64(bits)
    };
    let mut asked = 0;
    // SAFETY: `allocate` gives memory of its own.
    let made = unsafe {
        write(&value, |size| {
            asked = size;
            allocate(rt_gc::object::kind::BIGINT, size, region(to)).ok()
        })
    };
    // 64 bits are never too many, so only the memory can fail.
    made.unwrap_or_else(|_| {
        thrown(memory_error(rt_gc::OutOfMemory { size: asked }));
        0
    })
}

throwing! {
    /// The `bigint` of 64 bits at the byte `at`.
    fn rt_bytes_get_bigint(bytes: *mut u8, element: u32, at: i64, little: u8, region: u8) -> u64 = bytes_get_bigint;
}

/// Writes the low 64 bits of a `bigint` at the byte `at`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_set_bigint(bytes: *mut u8, at: i64, value: u64, little: u8) {
    // SAFETY: the contract of this function.
    let (bytes, value) = unsafe { (bytes_of(object(bytes)), read(value)) };
    bytes::set_long_at(bytes, place(at), value.as_i64_wrapping().cast_unsigned(), little != 0);
}

unsafe extern "C" fn bytes_to_base64(bytes: *mut u8, start: i64, end: i64, url: u8, pad: u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bytes_to_base64`; the bytes are read before the string is allocated.
    let data = unsafe { &bytes_of(object(bytes))[place(start)..place(end)] };
    let text = base64::encode(data, url != 0, pad != 0);
    or_throw(string_object::from_utf8(&text, region(to)), string_error)
}

unsafe extern "C" fn bytes_to_hex(bytes: *mut u8, start: i64, end: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bytes_to_hex`; the bytes are read before the string is allocated.
    let data = unsafe { &bytes_of(object(bytes))[place(start)..place(end)] };
    or_throw(string_object::from_utf8(&hex::encode(data, false), region(to)), string_error)
}

throwing! {
    /// The base64 of the bytes from `start` to `end`.
    fn rt_bytes_to_base64(bytes: *mut u8, start: i64, end: i64, url: u8, pad: u8, region: u8) -> *mut u8 = bytes_to_base64;
}
throwing! {
    /// The hexadecimal of the bytes from `start` to `end`, in lower case.
    fn rt_bytes_to_hex(bytes: *mut u8, start: i64, end: i64, region: u8) -> *mut u8 = bytes_to_hex;
}

/// Fills the array `bytes`, which has no byte in use, with what `decode` writes in its room.
///
/// # Safety
///
/// `bytes` is a live array of `u8`.
unsafe fn decoded(bytes: *mut u8, decode: impl FnOnce(&mut [u8]) -> Progress) -> i64 {
    let bytes = object(bytes);
    // SAFETY: the caller's contract; the slice ends before the length changes.
    let Progress { read, written, malformed } = unsafe {
        let room = room_of(bytes);
        let progress = decode(room);
        // The vector code may have written after the last byte.
        room[progress.written..].fill(0);
        progress
    };
    // SAFETY: the caller's contract.
    unsafe { bytes::resize(bytes, i64::try_from(written).unwrap_or(0)) };
    let read = i64::try_from(read).unwrap_or(0);
    if malformed { !read } else { read }
}

/// Fills `bytes`, which has none in use, with those of a base64 text: how many characters it read, or `!` of that when
/// what follows them is not base64.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_from_base64(bytes: *mut u8, text: *mut u8, url: u8, last: u32) -> i64 {
    // SAFETY: the contract of this function: a live array and a live string.
    unsafe {
        let text = string_object::bytes(object(text));
        decoded(bytes, |room| into::base64(text, room, url != 0, LastChunk::ALL[last as usize]))
    }
}

/// Fills `bytes`, which has none in use, with those of a hexadecimal text: how many characters it read, or `!` of that
/// when what follows them is not hexadecimal.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_from_hex(bytes: *mut u8, text: *mut u8) -> i64 {
    // SAFETY: the contract of this function: a live array and a live string.
    unsafe {
        let text = string_object::bytes(object(text));
        decoded(bytes, |room| into::hex(text, room))
    }
}

/// The functions of this module.
pub(crate) fn bytes_entry_points() -> [EntryPoint; 12] {
    named![
        rt_bytes_copy,
        rt_bytes_from_base64,
        rt_bytes_from_hex,
        rt_bytes_get_bigint,
        rt_bytes_get_number,
        rt_bytes_resize,
        rt_bytes_set_bigint,
        rt_bytes_set_number,
        rt_bytes_sort,
        rt_bytes_take,
        rt_bytes_to_base64,
        rt_bytes_to_hex
    ]
}
