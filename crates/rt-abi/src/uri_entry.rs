//! The entry points of `encodeURI` and its relatives (FR-011, 019 FR-015).

use std::ptr::NonNull;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw, thrown};
use crate::error::ErrorClass;
use crate::fail::{error, string_error};
use crate::string_methods::new_string;
use crate::string_object::bytes;
use crate::unwind::throwing;

/// What no function writes as an escape, besides letters and digits.
const MARKS: &[u8] = b"-_.!~*'()";
/// What `encodeURI` leaves as it is and `decodeURI` leaves as an escape.
const RESERVED: &[u8] = b";/?:@&=+$,#";
const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
/// The bytes of `%XX`.
const ESCAPE: usize = 3;

/// A lone surrogate, or an escape that is not of UTF-8.
struct Malformed;

/// `text` with its other characters as the escapes of their bytes. `text` is WTF-8: only a lone surrogate, which no
/// escape can write, is not of UTF-8.
fn encode(text: &[u8], is_component: bool) -> Result<Vec<u8>, Malformed> {
    std::str::from_utf8(text).map_err(|_| Malformed)?;
    let mut out = Vec::with_capacity(text.len());
    for &byte in text {
        let is_kept =
            byte.is_ascii_alphanumeric() || MARKS.contains(&byte) || (!is_component && RESERVED.contains(&byte));
        if is_kept {
            out.push(byte);
        } else {
            out.extend([b'%', DIGITS[usize::from(byte >> 4)], DIGITS[usize::from(byte & 15)]]);
        }
    }
    Ok(out)
}

/// The byte of the escape at the start of `text`.
fn escaped(text: &[u8]) -> Result<u8, Malformed> {
    let [b'%', high, low, ..] = *text else { return Err(Malformed) };
    let digit = |byte: u8| char::from(byte).to_digit(16).and_then(|digit| u8::try_from(digit).ok()).ok_or(Malformed);
    Ok(digit(high)? << 4 | digit(low)?)
}

/// `text` with the characters of its escapes, except those of the reserved characters when it is a whole URI.
fn decode(text: &[u8], is_component: bool) -> Result<Vec<u8>, Malformed> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(&byte) = rest.first() {
        if byte != b'%' {
            out.push(byte);
            rest = &rest[1..];
            continue;
        }
        let lead = escaped(rest)?;
        let length = match lead.leading_ones() {
            0 => 1,
            ones @ 2..=4 => ones as usize,
            _ => return Err(Malformed),
        };
        let mut character = [0; 4];
        for (at, place) in character.iter_mut().take(length).enumerate() {
            *place = escaped(rest.get(at * ESCAPE..).unwrap_or_default())?;
        }
        let character = &character[..length];
        std::str::from_utf8(character).map_err(|_| Malformed)?;
        let (written, after) = rest.split_at(length * ESCAPE);
        let is_left = !is_component && RESERVED.contains(&lead);
        out.extend_from_slice(if is_left { written } else { character });
        rest = after;
    }
    Ok(out)
}

/// The string made, or null with its error left to be thrown.
fn made(text: Result<Vec<u8>, Malformed>, to: u8) -> *mut u8 {
    match text {
        Ok(text) => or_throw(new_string(&text, region(to)), string_error),
        Err(Malformed) => thrown(error(ErrorClass::Uri, "ERR_URI", "The URI is malformed")),
    }
}

unsafe extern "C" fn uri_encode(s: *mut u8, component: u8, to: u8) -> *mut u8 {
    let text: NonNull<u8> = object(s);
    // SAFETY: the contract of `rt_string_uri_encode`: a live string.
    made(encode(unsafe { bytes(text) }, component != 0), to)
}

unsafe extern "C" fn uri_decode(s: *mut u8, component: u8, to: u8) -> *mut u8 {
    let text: NonNull<u8> = object(s);
    // SAFETY: the contract of `rt_string_uri_decode`: a live string.
    made(decode(unsafe { bytes(text) }, component != 0), to)
}

throwing! {
    /// `encodeURI(s)`, or `encodeURIComponent(s)` with `component`.
    fn rt_string_uri_encode(s: *mut u8, component: u8, region: u8) -> *mut u8 = uri_encode;
}
throwing! {
    /// `decodeURI(s)`, or `decodeURIComponent(s)` with `component`.
    fn rt_string_uri_decode(s: *mut u8, component: u8, region: u8) -> *mut u8 = uri_decode;
}

/// The functions of this module.
pub(crate) fn uri_entry_points() -> [EntryPoint; 2] {
    named![rt_string_uri_decode, rt_string_uri_encode]
}
