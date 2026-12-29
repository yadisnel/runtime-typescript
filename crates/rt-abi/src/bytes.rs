//! The bytes behind an `ArrayBuffer` (019 FR-013): an array of `u8` whose length is the `byteLength` of the buffer. The
//! typed arrays and `DataView` read and write numbers of other widths in them (`contracts/layouts.md`).

use std::ptr::NonNull;

use rt_gc::OutOfMemory;
use rt_gc::header::Region;
use rt_gc::object::header;
use rt_jsnum::number::to_uint32;

use crate::alloc::{grow, region_beside, set_buffer};
use crate::array::Array;

/// The type id and the size of an element: bytes without pointers.
const BYTE: (u32, u32) = (rt_gc::object::kind::RAW, 1);

/// The elements of the typed arrays, numbered as `std/lang/typed_arrays.ts` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Element {
    /// `Int8Array`.
    Int8 = 0,
    /// `Uint8Array`.
    Uint8 = 1,
    /// `Uint8ClampedArray`.
    Uint8Clamped = 2,
    /// `Int16Array`.
    Int16 = 3,
    /// `Uint16Array`.
    Uint16 = 4,
    /// `Int32Array`.
    Int32 = 5,
    /// `Uint32Array`.
    Uint32 = 6,
    /// `Float16Array`.
    Float16 = 7,
    /// `Float32Array`.
    Float32 = 8,
    /// `Float64Array`.
    Float64 = 9,
    /// `BigInt64Array`.
    BigInt64 = 10,
    /// `BigUint64Array`.
    BigUint64 = 11,
}

impl Element {
    /// Every element, in the order of its number.
    pub const ALL: [Self; 12] = [
        Self::Int8,
        Self::Uint8,
        Self::Uint8Clamped,
        Self::Int16,
        Self::Uint16,
        Self::Int32,
        Self::Uint32,
        Self::Float16,
        Self::Float32,
        Self::Float64,
        Self::BigInt64,
        Self::BigUint64,
    ];

    /// The bytes of one.
    #[must_use]
    pub const fn width(self) -> usize {
        match self {
            Self::Int8 | Self::Uint8 | Self::Uint8Clamped => 1,
            Self::Int16 | Self::Uint16 | Self::Float16 => 2,
            Self::Int32 | Self::Uint32 | Self::Float32 => 4,
            Self::Float64 | Self::BigInt64 | Self::BigUint64 => 8,
        }
    }
}

/// The bytes in use of an array of them.
///
/// # Safety
///
/// `bytes` is a live array of `u8`, and nothing else reads or writes its elements while the slice is in use.
#[must_use]
pub unsafe fn bytes_of<'a>(bytes: NonNull<u8>) -> &'a mut [u8] {
    // SAFETY: the caller's contract; the length is never above the capacity.
    unsafe {
        let array = bytes.cast::<Array>().as_ref();
        slice_of(array, array.length)
    }
}

/// All the bytes an array of them has room for. Those past its length are zero.
///
/// # Safety
///
/// As in [`bytes_of`].
#[must_use]
pub unsafe fn room_of<'a>(bytes: NonNull<u8>) -> &'a mut [u8] {
    // SAFETY: the caller's contract.
    unsafe {
        let array = bytes.cast::<Array>().as_ref();
        slice_of(array, array.capacity)
    }
}

/// # Safety
///
/// `array` has room for `length` bytes, which nothing else uses.
unsafe fn slice_of<'a>(array: &Array, length: i64) -> &'a mut [u8] {
    let first = NonNull::new(array.elements).unwrap_or(NonNull::dangling());
    // SAFETY: the caller's contract; an array without a buffer has no room.
    unsafe { std::slice::from_raw_parts_mut(first.as_ptr(), usize::try_from(length).unwrap_or(0)) }
}

/// Changes how many bytes are in use, up to the room there is. The new ones are zero.
///
/// # Safety
///
/// As in [`bytes_of`].
pub unsafe fn resize(bytes: NonNull<u8>, length: i64) {
    // SAFETY: the caller's contract.
    unsafe {
        let array = bytes.cast::<Array>().as_mut();
        let length = length.clamp(0, array.capacity);
        if length < array.length {
            let dropped = usize::try_from(length).unwrap_or(0);
            slice_of(array, array.length)[dropped..].fill(0);
        }
        array.length = length;
    }
}

/// Makes the bytes of `bytes` those of `parts`, one after the other.
///
/// # Errors
///
/// [`OutOfMemory`] when the core has no room; the array is as before.
///
/// # Safety
///
/// As in [`bytes_of`]; the caller keeps the array alive, and none of the parts is of it.
pub unsafe fn fill(bytes: NonNull<u8>, parts: &[&[u8]]) -> Result<(), OutOfMemory> {
    let length = i64::try_from(parts.iter().map(|part| part.len()).sum::<usize>()).unwrap_or(i64::MAX);
    // SAFETY: the caller's contract; the array has room for the parts from `grow` on.
    unsafe {
        grow(bytes, BYTE, length)?;
        resize(bytes, length);
        let mut rest = bytes_of(bytes);
        for part in parts {
            let (start, after) = rest.split_at_mut(part.len());
            start.copy_from_slice(part);
            rest = after;
        }
    }
    Ok(())
}

/// Gives the bytes of `from` to `to`, which has none, and leaves `from` without them.
///
/// # Errors
///
/// [`OutOfMemory`] when they must be copied, since the arena of `from` ends before `to`, and the core has no room. Then
/// both are as before.
///
/// # Safety
///
/// Two live arrays of `u8`; the caller keeps them alive.
pub unsafe fn take(to: NonNull<u8>, from: NonNull<u8>) -> Result<(), OutOfMemory> {
    // SAFETY: the caller's contract.
    unsafe {
        let (target, source) = (to.cast::<Array>(), from.cast::<Array>());
        let (length, capacity) = (source.as_ref().length, source.as_ref().capacity);
        if let Some(buffer) = source.as_ref().buffer() {
            let ends_first = header(buffer.cast()).region() == Region::Arena && region_beside(to) == Region::Heap;
            if ends_first {
                grow(to, BYTE, capacity)?;
                (*target.as_ptr()).length = length;
                bytes_of(to).copy_from_slice(bytes_of(from));
            } else {
                set_buffer(target, buffer, capacity);
                (*target.as_ptr()).length = length;
            }
        }
        let source = source.as_ptr();
        (*source).length = 0;
        (*source).capacity = 0;
        (*source).elements = std::ptr::null_mut();
    }
    Ok(())
}

/// The `N` bytes at `at`, the least significant first.
fn word<const N: usize>(bytes: &[u8], at: usize, little: bool) -> [u8; N] {
    let mut word = [0; N];
    word.copy_from_slice(&bytes[at..at + N]);
    if !little {
        word.reverse();
    }
    word
}

fn put<const N: usize>(bytes: &mut [u8], at: usize, mut word: [u8; N], little: bool) {
    if !little {
        word.reverse();
    }
    bytes[at..at + N].copy_from_slice(&word);
}

/// The number at the byte `at`; 0 for an element whose value is a `bigint`, which [`long_at`] reads.
#[must_use]
pub fn number_at(bytes: &[u8], element: Element, at: usize, little: bool) -> f64 {
    match element {
        Element::Int8 => f64::from(i8::from_le_bytes(word(bytes, at, little))),
        Element::Uint8 | Element::Uint8Clamped => f64::from(bytes[at]),
        Element::Int16 => f64::from(i16::from_le_bytes(word(bytes, at, little))),
        Element::Uint16 => f64::from(u16::from_le_bytes(word(bytes, at, little))),
        Element::Int32 => f64::from(i32::from_le_bytes(word(bytes, at, little))),
        Element::Uint32 => f64::from(u32::from_le_bytes(word(bytes, at, little))),
        Element::Float16 => from_half(u16::from_le_bytes(word(bytes, at, little))),
        Element::Float32 => f64::from(f32::from_le_bytes(word(bytes, at, little))),
        Element::Float64 => f64::from_le_bytes(word(bytes, at, little)),
        Element::BigInt64 | Element::BigUint64 => 0.0,
    }
}

/// Writes `value` at the byte `at` as ECMAScript turns it into an `element`; nothing for one whose value is a `bigint`,
/// which [`set_long_at`] writes.
pub fn set_number_at(bytes: &mut [u8], element: Element, at: usize, value: f64, little: bool) {
    let [a, b, c, d] = to_uint32(value).to_le_bytes();
    match element {
        Element::Int8 | Element::Uint8 => bytes[at] = a,
        Element::Uint8Clamped => bytes[at] = clamped(value),
        Element::Int16 | Element::Uint16 => put(bytes, at, [a, b], little),
        Element::Int32 | Element::Uint32 => put(bytes, at, [a, b, c, d], little),
        Element::Float16 => {
            let [a, b, ..] = HALF.bits_of(value).to_le_bytes();
            put(bytes, at, [a, b], little);
        }
        Element::Float32 => put(bytes, at, SINGLE.bits_of(value).to_le_bytes(), little),
        Element::Float64 => put(bytes, at, value.to_le_bytes(), little),
        Element::BigInt64 | Element::BigUint64 => {}
    }
}

/// The 64 bits at the byte `at`.
#[must_use]
pub fn long_at(bytes: &[u8], at: usize, little: bool) -> u64 {
    u64::from_le_bytes(word(bytes, at, little))
}

/// Writes 64 bits at the byte `at`.
pub fn set_long_at(bytes: &mut [u8], at: usize, value: u64, little: bool) {
    put(bytes, at, value.to_le_bytes(), little);
}

/// `ToUint8Clamp`: the nearest integer from 0 to 255, a tie going to the even one, and 0 for a NaN.
fn clamped(value: f64) -> u8 {
    to_uint32(value.round_ties_even().clamp(0.0, 255.0)).to_le_bytes()[0]
}

/// A binary format of IEEE 754 narrower than an `f64`.
struct Format {
    fraction_bits: u8,
    /// The exponents of the least and of the greatest number with its whole fraction.
    exponents: (i32, i32),
    infinity: u32,
    nan: u32,
    sign: u32,
}

const HALF: Format = Format { fraction_bits: 10, exponents: (-14, 15), infinity: 0x7c00, nan: 0x7e00, sign: 0x8000 };
const SINGLE: Format =
    Format { fraction_bits: 23, exponents: (-126, 127), infinity: 0x7f80_0000, nan: 0x7fc0_0000, sign: 0x8000_0000 };

impl Format {
    /// The bits of the number of this format nearest to `value`, a tie going to the even one.
    fn bits_of(&self, value: f64) -> u32 {
        if value.is_nan() {
            return self.nan;
        }
        let sign = if value.is_sign_negative() { self.sign } else { 0 };
        let (least, greatest) = self.exponents;
        let own = i32::try_from(value.abs().to_bits() >> 52).unwrap_or(0) - 1023;
        if own > greatest {
            return sign | self.infinity;
        }
        let exponent = own.max(least);
        let step = 2.0_f64.powi(exponent - i32::from(self.fraction_bits));
        let units = to_uint32((value.abs() / step).round_ties_even());
        // The units have the leading 1, which adds 1 to the exponent, except in a number below the least exponent.
        sign | (((exponent - least).cast_unsigned() << self.fraction_bits) + units)
    }
}

/// The number of a 16-bit float.
fn from_half(bits: u16) -> f64 {
    let bits = u32::from(bits);
    let (exponent, fraction) = ((bits & HALF.infinity) >> HALF.fraction_bits, bits & ((1 << HALF.fraction_bits) - 1));
    // The least number above zero is 2^-24.
    let size = match exponent {
        31 if fraction == 0 => f64::INFINITY,
        31 => f64::NAN,
        0 => f64::from(fraction) * 2.0_f64.powi(-24),
        _ => f64::from(fraction | 1 << HALF.fraction_bits) * 2.0_f64.powi(exponent.cast_signed() - 25),
    };
    if bits & HALF.sign == 0 { size } else { -size }
}

/// Orders the elements of `bytes`, a whole number of them: the lowest first, -0 before 0 and every NaN at the end.
pub fn sort(bytes: &mut [u8], element: Element) {
    match element {
        Element::Int8 => sort_by(bytes, |word| i64::from(i8::from_le_bytes(word))),
        Element::Uint8 | Element::Uint8Clamped => sort_by(bytes, |[byte]| i64::from(byte)),
        Element::Int16 => sort_by(bytes, |word| i64::from(i16::from_le_bytes(word))),
        Element::Uint16 => sort_by(bytes, |word| i64::from(u16::from_le_bytes(word))),
        Element::Int32 => sort_by(bytes, |word| i64::from(i32::from_le_bytes(word))),
        Element::Uint32 => sort_by(bytes, |word| i64::from(u32::from_le_bytes(word))),
        Element::Float16 => sort_by(bytes, |word| order(from_half(u16::from_le_bytes(word)))),
        Element::Float32 => sort_by(bytes, |word| order(f64::from(f32::from_le_bytes(word)))),
        Element::Float64 => sort_by(bytes, |word| order(f64::from_le_bytes(word))),
        Element::BigInt64 => sort_by(bytes, i64::from_le_bytes),
        Element::BigUint64 => sort_by(bytes, |word| (u64::from_le_bytes(word) ^ (1 << 63)).cast_signed()),
    }
}

fn sort_by<const N: usize>(bytes: &mut [u8], key: impl Fn([u8; N]) -> i64) {
    bytes.as_chunks_mut::<N>().0.sort_unstable_by_key(|word| key(*word));
}

/// An integer with the order of the numbers.
fn order(value: f64) -> i64 {
    if value.is_nan() {
        return i64::MAX;
    }
    let bits = value.to_bits().cast_signed();
    // Below zero, the greater the bits the lower the number.
    if bits < 0 { bits ^ i64::MAX } else { bits }
}
