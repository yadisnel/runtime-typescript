//! The functions of `TextEncoder`, `TextDecoder`, `atob` and `btoa` (021 FR-006), which `rt-std-web` computes. What a
//! decoder keeps is in an array of bytes of the program.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_std_encoding::base64;
use rt_std_lang::wtf8::code_points;
use rt_std_web::encoding::{Encoding, Options, STATE_BYTES, State, decode};
use rt_std_web::forgiving;

use crate::alloc::region;
use crate::bytes::bytes_of;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_methods::new_string;
use crate::string_object::bytes;
use crate::unwind::throwing;
use crate::url_entry::text;

/// What a decoder is asked for, added up in a number.
const FATAL: i64 = 1;
const KEEPS_MARK: i64 = 2;
const IS_PARTIAL: i64 = 4;
/// What `rt_base64_read` and `rt_base64_write` give for a text that they do not take: no result has this character.
const REFUSED: &str = "\u{100}";

fn count(size: usize) -> i64 {
    i64::try_from(size).unwrap_or(i64::MAX)
}

/// A place that compiled code checked.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

/// The number of the encoding that `label` names, or -1.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_encoding_number(label: *mut u8) -> i64 {
    // SAFETY: the contract of this function.
    let label = unsafe { text(label) };
    Encoding::of_label(&label).map_or(-1, |encoding| encoding as i64)
}

/// How many bytes `s` has in UTF-8.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_encoding_size(s: *mut u8) -> i64 {
    // SAFETY: the contract of this function. A lone surrogate has as many bytes as the U+FFFD in its place.
    count(unsafe { bytes(object(s)) }.len())
}

/// How many UTF-16 units the first `size` bytes of `s` are, which end with a character.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_encoding_units(s: *mut u8, size: i64) -> i64 {
    // SAFETY: the contract of this function.
    let bytes = unsafe { bytes(object(s)) };
    count(code_points(&bytes[..place(size)]).map(|point| if point > 0xFFFF { 2 } else { 1 }).sum())
}

/// Writes `s` in UTF-8 in `to`, from its byte `start` to its byte `end`: the characters that fit whole. Gives how many
/// bytes it wrote.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_encoding_put(to: *mut u8, start: i64, end: i64, s: *mut u8) -> i64 {
    // SAFETY: the contract of this function: a string and an array of bytes, which share nothing.
    let (s, to) = unsafe { (text(s), &mut bytes_of(object(to))[place(start)..place(end)]) };
    let size = s.floor_char_boundary(to.len());
    to[..size].copy_from_slice(&s.as_bytes()[..size]);
    count(size)
}

unsafe extern "C" fn name(encoding: i64, to: u8) -> *mut u8 {
    let name = Encoding::ALL[place(encoding)].name();
    or_throw(new_string(name.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn decoded(
    encoding: i64,
    state: *mut u8,
    input: *mut u8,
    start: i64,
    end: i64,
    asked: i64,
    to: u8,
) -> *mut u8 {
    let has = |what: i64| asked & what != 0;
    let options = Options { fatal: has(FATAL), keeps_mark: has(KEEPS_MARK), is_partial: has(IS_PARTIAL) };
    let encoding = Encoding::ALL[place(encoding)];
    // SAFETY: the contract of `rt_encoding_decode`: an array of `STATE_BYTES` bytes.
    let mut kept = unsafe { bytes_of(object(state)) }.first_chunk::<STATE_BYTES>().copied().map(State::from_bytes);
    let kept = kept.get_or_insert_default();
    // SAFETY: the same; `kept` is a copy, so `input` may be the array of the state.
    let text = decode(encoding, kept, unsafe { &bytes_of(object(input))[place(start)..place(end)] }, options);
    // SAFETY: as above.
    let place_of_state = unsafe { bytes_of(object(state)) };
    place_of_state[..STATE_BYTES].copy_from_slice(&kept.to_bytes());
    let Ok(text) = text else {
        let message = format!("The encoded data was not valid for encoding {}", encoding.name());
        return thrown(error(ErrorClass::Type, "ERR_ENCODING_INVALID_DATA", &message));
    };
    or_throw(new_string(text.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn read_base64(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_base64_read`.
    let read = forgiving::decode(unsafe { bytes(object(s)) });
    let text: String = read.map_or_else(|| REFUSED.into(), |bytes| bytes.into_iter().map(char::from).collect());
    or_throw(new_string(text.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn write_base64(s: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_base64_write`.
    let points = code_points(unsafe { bytes(object(s)) });
    let read: Option<Vec<u8>> = points.map(|point| u8::try_from(point).ok()).collect();
    let text = read.map_or_else(|| REFUSED.as_bytes().to_vec(), |bytes| base64::encode(&bytes, false, true));
    or_throw(new_string(&text, region(to)), string_error)
}

throwing! {
    /// The name of an encoding, in lower case.
    fn rt_encoding_name(encoding: i64, region: u8) -> *mut u8 = name;
}
throwing! {
    /// The text of the bytes from `start` to `end`, the next ones of a decoder that keeps what it needs in `state`.
    fn rt_encoding_decode(
        encoding: i64, state: *mut u8, input: *mut u8, start: i64, end: i64, asked: i64, region: u8
    ) -> *mut u8 = decoded;
}
throwing! {
    /// `atob(s)`, or a text with U+0100 when `s` is not base64.
    fn rt_base64_read(s: *mut u8, region: u8) -> *mut u8 = read_base64;
}
throwing! {
    /// `btoa(s)`, or a text with U+0100 when `s` has a character above U+00FF.
    fn rt_base64_write(s: *mut u8, region: u8) -> *mut u8 = write_base64;
}

pub(crate) fn encoding_entry_points() -> [EntryPoint; 8] {
    named![
        rt_base64_read,
        rt_base64_write,
        rt_encoding_decode,
        rt_encoding_name,
        rt_encoding_number,
        rt_encoding_put,
        rt_encoding_size,
        rt_encoding_units
    ]
}
