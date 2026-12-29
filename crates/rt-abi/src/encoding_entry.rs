//! What `rt:encoding` asks of the runtime (027): bytes as base64, base32 or hexadecimal, and back, over `rt-std-encoding`.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use rt_std_encoding::{Malformed, base32, base64, hex};

use crate::alloc::region;
use crate::bytes::{self, bytes_of, room_of};
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string_object;
use crate::unwind::throwing;

/// The formats, in the two low bits of the number that says one.
const BASE64: i32 = 0;
const BASE32: i32 = 1;
const FORMATS: i32 = 3;
/// The alphabet for URLs, that of Crockford or the upper case.
const OTHER_ALPHABET: i32 = 4;
/// The padding of what is written, and the strict rules of what is read.
const WHOLE: i32 = 8;

fn alphabet(format: i32) -> base32::Alphabet {
    if format & OTHER_ALPHABET == 0 { base32::Alphabet::Rfc4648 } else { base32::Alphabet::Crockford }
}

fn encode(format: i32, data: &[u8]) -> Vec<u8> {
    let (is_other, is_whole) = (format & OTHER_ALPHABET != 0, format & WHOLE != 0);
    match format & FORMATS {
        BASE64 => base64::encode(data, is_other, is_whole),
        BASE32 => base32::encode(data, alphabet(format), is_whole),
        _ => hex::encode(data, is_other),
    }
}

fn decode(format: i32, text: &[u8]) -> Result<Vec<u8>, Malformed> {
    match format & FORMATS {
        BASE64 => {
            let options = base64::Options { url: format & OTHER_ALPHABET != 0, strict: format & WHOLE != 0 };
            base64::decode(text, options)
        }
        BASE32 => base32::decode(text, alphabet(format)),
        _ => hex::decode(text),
    }
}

/// A place that compiled code checked.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

unsafe extern "C" fn to_encoded(format: i32, bytes: *mut u8, start: i64, end: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_bytes_to_encoded`; the bytes are read before the string is allocated.
    let data = unsafe { &bytes_of(object(bytes))[place(start)..place(end)] };
    or_throw(string_object::from_utf8(&encode(format, data), region(to)), string_error)
}

throwing! {
    /// The text in `format` of the bytes from `start` to `end`.
    fn rt_bytes_to_encoded(format: i32, bytes: *mut u8, start: i64, end: i64, region: u8) -> *mut u8 = to_encoded;
}

/// Fills `bytes`, which has none in use and room for one for each character, with those of a text in `format`: how many
/// they are, or `!` of the place of the character that does not belong.
///
/// # Safety
///
/// See the module.
///
/// # Panics
///
/// When there is not that room.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bytes_from_encoded(format: i32, bytes: *mut u8, text: *mut u8) -> i64 {
    // SAFETY: the contract of this function: a live string.
    let decoded = decode(format, unsafe { string_object::bytes(object(text)) });
    let count = |at: usize| i64::try_from(at).unwrap_or(i64::MAX);
    match decoded {
        Ok(data) => {
            let bytes = object(bytes);
            // SAFETY: the contract of this function: a live array, whose slice ends before the length changes.
            unsafe {
                room_of(bytes)[..data.len()].copy_from_slice(&data);
                bytes::resize(bytes, count(data.len()));
            }
            count(data.len())
        }
        Err(malformed) => !count(malformed.at),
    }
}

/// The functions of this module.
pub(crate) fn encoding_entry_points() -> [EntryPoint; 2] {
    named![rt_bytes_from_encoded, rt_bytes_to_encoded]
}
