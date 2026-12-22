//! What the code that the compiler makes for `JSON.stringify` calls (019 FR-009), over the writer of `rt-std-json`. The
//! text goes in an append buffer (`rt_string_buffer_new`).
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::Cell;
use std::ptr::NonNull;

use rt_gc::generations::write_barrier;
use rt_gc::header::Region;
use rt_gc::object::kind;
use rt_std_json::{indented, write_f64, write_integer, write_string};

use crate::alloc::grow;
use crate::array::Array;
use crate::entry::{DONE, EntryPoint, named, object, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, memory_error, string_error};
use crate::string_methods::{append_bytes, buffer_text, new_string};
use crate::string_object::bytes;
use crate::unwind::throwing;

/// An element that is a pointer.
const POINTERS: (u32, u32) = (kind::POINTER, 8);

thread_local! {
    /// The bytes of the value being written, whose memory the next one uses again.
    static PIECE: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
}

/// Adds to `buffer` what `write` writes.
///
/// # Safety
///
/// `buffer` is a live append buffer.
unsafe fn write(buffer: *mut u8, write: impl FnOnce(&mut Vec<u8>)) -> usize {
    let mut piece = PIECE.take();
    piece.clear();
    write(&mut piece);
    // SAFETY: the caller's contract.
    let added = unsafe { append_bytes(object(buffer), &piece) };
    PIECE.set(piece);
    added.map_or_else(|failure| thrown(string_error(failure)).addr(), |()| DONE)
}

unsafe extern "C" fn json_string(buffer: *mut u8, s: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_string`.
    unsafe { write(buffer, |out| write_string(out, bytes(object(s)))) }
}

unsafe extern "C" fn json_number(buffer: *mut u8, value: f64) -> usize {
    // SAFETY: the contract of `rt_json_number`.
    unsafe { write(buffer, |out| write_f64(out, value)) }
}

unsafe extern "C" fn json_integer(buffer: *mut u8, value: i64, is_unsigned: u8) -> usize {
    let is_negative = is_unsigned == 0 && value < 0;
    let magnitude = if is_negative { value.unsigned_abs() } else { value.cast_unsigned() };
    // SAFETY: the contract of `rt_json_integer`.
    unsafe { write(buffer, |out| write_integer(out, is_negative, magnitude)) }
}

unsafe extern "C" fn json_key(buffer: *mut u8, key: *mut u8) -> usize {
    // SAFETY: the contract of `rt_json_key`.
    unsafe {
        let is_first = buffer_text(object(buffer)).last() == Some(&b'{');
        write(buffer, |out| {
            if !is_first {
                out.push(b',');
            }
            write_string(out, bytes(object(key)));
            out.push(b':');
        })
    }
}

throwing! {
    /// Adds the JSON of a string.
    fn rt_json_string(buffer: *mut u8, s: *mut u8) -> () = json_string;
}
throwing! {
    /// Adds the JSON of a number.
    fn rt_json_number(buffer: *mut u8, value: f64) -> () = json_number;
}
throwing! {
    /// Adds the digits of an integer, a `u64` with `is_unsigned`.
    fn rt_json_integer(buffer: *mut u8, value: i64, is_unsigned: u8) -> () = json_integer;
}
throwing! {
    /// Adds the key of the next value, after a comma unless its object starts.
    fn rt_json_key(buffer: *mut u8, key: *mut u8) -> () = json_key;
}

unsafe extern "C" fn json_enter(open: *mut u8, value: *mut u8) -> usize {
    let (open, value) = (object(open), object(value));
    // SAFETY: the contract of `rt_json_enter`; the array has room for the value after it grows.
    unsafe {
        let array = open.cast::<Array>();
        let length = usize::try_from((*array.as_ptr()).length).unwrap_or(0);
        let first = NonNull::new((*array.as_ptr()).elements).unwrap_or(NonNull::dangling()).cast::<NonNull<u8>>();
        if length > 0 && std::slice::from_raw_parts(first.as_ptr(), length).contains(&value) {
            let message = "The value holds itself, and JSON has no way to write it";
            return thrown(error(ErrorClass::Type, "ERR_JSON_CYCLE", message)).addr();
        }
        let after = i64::try_from(length + 1).unwrap_or(i64::MAX);
        if let Err(failure) = grow(open, POINTERS, after) {
            return thrown(memory_error(failure)).addr();
        }
        let elements = NonNull::new((*array.as_ptr()).elements).expect("an array with room");
        let place = elements.cast::<NonNull<u8>>().add(length);
        let _ = write_barrier(open, place.as_ptr().cast_const().cast(), value.as_ptr());
        place.write(value);
        (*array.as_ptr()).length = after;
    }
    DONE
}

throwing! {
    /// Adds an object to `open`, those whose text has not ended, or throws when it is one of them.
    fn rt_json_enter(open: *mut u8, value: *mut u8) -> () = json_enter;
}

/// Takes out of `open` the last object.
///
/// # Safety
///
/// `open` is a live array of objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_json_leave(open: *mut u8) {
    // SAFETY: the contract of this function.
    unsafe { (*object(open).cast::<Array>().as_ptr()).length -= 1 };
}

extern "C" fn json_bigint_fail() -> usize {
    thrown(error(ErrorClass::Type, "ERR_JSON_BIGINT", "JSON has no way to write a bigint")).addr()
}

throwing! {
    /// Throws the error of a `bigint` in the value.
    fn rt_json_bigint_fail() -> () = json_bigint_fail;
}

unsafe extern "C" fn json_indent(text: *mut u8, indent: *mut u8, to: u8) -> *mut u8 {
    let region = if to == 0 { Region::Heap } else { Region::Arena };
    // SAFETY: the contract of `rt_json_indent`.
    let lines = unsafe { indented(bytes(object(text)), bytes(object(indent))) };
    new_string(&lines, region).map_or_else(|failure| thrown(string_error(failure)), NonNull::as_ptr)
}

throwing! {
    /// The JSON `text`, which is in one line, with a line for each entry and `indent` for each level.
    fn rt_json_indent(text: *mut u8, indent: *mut u8, region: u8) -> *mut u8 = json_indent;
}

/// The functions of this module.
pub(crate) fn json_write_entry_points() -> [EntryPoint; 8] {
    named![
        rt_json_bigint_fail,
        rt_json_enter,
        rt_json_indent,
        rt_json_integer,
        rt_json_key,
        rt_json_leave,
        rt_json_number,
        rt_json_string
    ]
}
