//! The constants a compiler writes in read-only memory: the bytes of a string and of a `bigint` as the runtime reads
//! them, with immortal headers (011 FR-010). An image starts at a multiple of 16.

use std::ptr::NonNull;

use rt_gc::header::Header;
use rt_gc::object::kind;
use rt_jsnum::bigint::BigInt;

use crate::bigint::inline;
use crate::string::{StringError, check_byte_length, hash_bytes, measure};

/// The object of the string whose WTF-8 bytes are `text`.
///
/// # Errors
///
/// [`StringError::TooLong`] past the longest string.
pub fn string(text: &[u8]) -> Result<Vec<u8>, StringError> {
    let byte_length = check_byte_length(text.len() as u64)?;
    let (utf16_length, flags) = measure(text);
    let mut out = Header::immortal(kind::STRING).bits().to_le_bytes().to_vec();
    for field in [byte_length, utf16_length, flags, hash_bytes(text)] {
        out.extend(field.to_le_bytes());
    }
    // No UTF-16 index: nobody writes a literal, so it is read from its start.
    out.extend(0_u64.to_le_bytes());
    out.extend(text);
    Ok(out)
}

/// The object of some bytes of the runtime, after their length. No value of the program has this kind.
#[must_use]
pub fn bytes(bytes: &[u8]) -> Vec<u8> {
    let mut out = Header::immortal(kind::RAW).bits().to_le_bytes().to_vec();
    out.extend((bytes.len() as u64).to_le_bytes());
    out.extend(bytes);
    out
}

/// The bytes of the object that [`bytes`] makes.
///
/// # Safety
///
/// `object` is one in read-only memory, which lasts as long as the program.
#[must_use]
pub unsafe fn constant_bytes(object: NonNull<u8>) -> &'static [u8] {
    // SAFETY: the length and the bytes are after the header, which has the size of a word.
    unsafe {
        let length = object.add(size_of::<Header>()).cast::<u64>().read();
        let first = object.add(size_of::<Header>() + size_of::<u64>());
        std::slice::from_raw_parts(first.as_ptr(), usize::try_from(length).unwrap_or_default())
    }
}

/// A `bigint` constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BigIntImage {
    /// The word of a value of up to 62 bits.
    Inline(u64),
    /// The object with the limbs of any other value, whose word is its address.
    Limbs(Vec<u8>),
}

/// The constant with these decimal digits, after a `-` when it is negative; `None` when they are not a number.
#[must_use]
pub fn bigint(digits: &str) -> Option<BigIntImage> {
    let (negative, magnitude) = digits.strip_prefix('-').map_or((false, digits), |rest| (true, rest));
    let magnitude = BigInt::parse_radix(magnitude, 10)?;
    let value = if negative { magnitude.neg() } else { magnitude };
    if value.bit_len() <= 62
        && let Some(word) = inline(value.as_i64_wrapping())
    {
        return Some(BigIntImage::Inline(word));
    }
    let limbs = value.limbs();
    let count = u32::try_from(limbs.len().div_ceil(2)).ok()?;
    let mut out = Header::immortal(kind::BIGINT).bits().to_le_bytes().to_vec();
    out.extend(u32::from(value.is_neg()).to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(limbs.iter().flat_map(|half| half.to_le_bytes()));
    out.resize(out.len().next_multiple_of(8), 0);
    Some(BigIntImage::Limbs(out))
}
