//! The strings and the bytes of a program, seen where they are (010 `contracts/layouts.md`).
#![expect(unsafe_code)]

use std::borrow::Cow;
use std::ffi::c_void;
use std::slice;

/// The fields before the bytes of a string.
#[repr(C)]
struct Text {
    header: u64,
    length: u32,
    units: u32,
    flags: u32,
    hash: u32,
    index: *const u8,
}

/// The bit of the flags of a string with half of a surrogate pair.
const LONE_SURROGATES: u32 = 1 << 1;

/// An array.
#[repr(C)]
struct Array {
    header: u64,
    length: i64,
    capacity: i64,
    elements: *mut u8,
}

unsafe extern "C-unwind" {
    /// A string of the program with a copy of UTF-8 bytes.
    fn rt_ffi_text(start: *const u8, length: usize, region: u8) -> *mut u8;
    /// An array of `u8` of the program with a copy of the bytes.
    fn rt_ffi_bytes(start: *const u8, length: usize, region: u8) -> *mut u8;
}

/// The text of a string, with U+FFFD in the place of each lone surrogate (D-018).
///
/// # Safety
///
/// `string` is a string of the program that lives longer than what this gives.
#[must_use]
pub unsafe fn text<'a>(string: *const u8) -> Cow<'a, str> {
    // SAFETY: the caller's contract; a string starts with these fields and its bytes follow them.
    let (fields, bytes) = unsafe {
        let fields = &*string.cast::<c_void>().cast::<Text>();
        let start = string.add(size_of::<Text>());
        (fields, slice::from_raw_parts(start, usize::try_from(fields.length).unwrap_or_default()))
    };
    if fields.flags & LONE_SURROGATES == 0 {
        // SAFETY: a string without lone surrogates is UTF-8.
        return Cow::Borrowed(unsafe { str::from_utf8_unchecked(bytes) });
    }
    // A surrogate has three bytes in WTF-8, and `from_utf8_lossy` would give a character for each.
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Err(error) = str::from_utf8(rest) {
        let (right, wrong) = rest.split_at(error.valid_up_to());
        out.push_str(&String::from_utf8_lossy(right));
        out.push('\u{FFFD}');
        rest = wrong.get(3..).unwrap_or_default();
    }
    out.push_str(&String::from_utf8_lossy(rest));
    Cow::Owned(out)
}

/// The part of an array that a value of bytes sees.
///
/// # Safety
///
/// `array` is an array of `u8` of the program that has `length` bytes from `start` on, lives longer than what this
/// gives and is not written meanwhile.
#[must_use]
pub unsafe fn bytes<'a>(array: *const u8, start: i64, length: i64) -> &'a [u8] {
    // SAFETY: the caller's contract.
    unsafe { bytes_mut(array, start, length) }
}

/// The same bytes, to be written.
///
/// # Safety
///
/// That of [`bytes`], and nothing else reads or writes them meanwhile.
#[must_use]
pub unsafe fn bytes_mut<'a>(array: *const u8, start: i64, length: i64) -> &'a mut [u8] {
    let (Ok(start), Ok(length)) = (usize::try_from(start), usize::try_from(length)) else { return &mut [] };
    if length == 0 {
        // The array may have no buffer.
        return &mut [];
    }
    // SAFETY: the caller's contract.
    unsafe { slice::from_raw_parts_mut((*array.cast::<c_void>().cast::<Array>()).elements.add(start), length) }
}

/// Gives a text to the program, in the region that the call asked for.
#[must_use]
pub fn give_text(text: &str, region: u8) -> *mut u8 {
    // SAFETY: the runtime copies the bytes, which are UTF-8.
    unsafe { rt_ffi_text(text.as_ptr(), text.len(), region) }
}

/// Gives bytes to the program, in the region that the call asked for.
#[must_use]
pub fn give_bytes(bytes: &[u8], region: u8) -> *mut u8 {
    // SAFETY: the runtime copies the bytes.
    unsafe { rt_ffi_bytes(bytes.as_ptr(), bytes.len(), region) }
}
