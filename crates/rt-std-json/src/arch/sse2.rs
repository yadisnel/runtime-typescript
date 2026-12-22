//! The classification of a block with SSE2, which every x86-64 processor has.

use std::arch::x86_64::{
    __m128i, _mm_cmpeq_epi8, _mm_loadu_si128, _mm_min_epu8, _mm_movemask_epi8, _mm_or_si128, _mm_set1_epi8,
};

use super::LANES;
use crate::scan::{BLOCK, Masks, Walk};

/// [`super::blocks`] with the classification of this module.
#[target_feature(enable = "sse2")]
pub fn walk(text: &[u8], walk: &mut Walk) {
    super::blocks(text, walk, |block| classify(block));
}

#[inline]
#[target_feature(enable = "sse2")]
fn load(bytes: &[u8; LANES]) -> __m128i {
    // SAFETY: the array has the sixteen bytes that are read, and the instruction asks for no alignment.
    unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "sse2")]
fn all(byte: u8) -> __m128i {
    _mm_set1_epi8(byte.cast_signed())
}

#[inline]
#[target_feature(enable = "sse2")]
fn is(v: __m128i, byte: u8) -> __m128i {
    _mm_cmpeq_epi8(v, all(byte))
}

#[inline]
#[target_feature(enable = "sse2")]
fn either(a: __m128i, b: __m128i) -> __m128i {
    _mm_or_si128(a, b)
}

#[inline]
#[target_feature(enable = "sse2")]
fn control(v: __m128i) -> __m128i {
    _mm_cmpeq_epi8(_mm_min_epu8(v, all(0x1f)), v)
}

#[inline]
#[target_feature(enable = "sse2")]
fn operator(v: __m128i) -> __m128i {
    // The bit 0x20 is what tells `[` from `{` and `]` from `}`.
    let brace = either(v, all(0x20));
    either(either(is(brace, b'{'), is(brace, b'}')), either(is(v, b':'), is(v, b',')))
}

#[inline]
#[target_feature(enable = "sse2")]
fn space(v: __m128i) -> __m128i {
    either(either(is(v, b' '), is(v, b'\t')), either(is(v, b'\n'), is(v, b'\r')))
}

/// One bit for each byte of the four vectors, whose bytes are all ones or all zeros.
#[inline]
#[target_feature(enable = "sse2")]
fn bits(a: __m128i, b: __m128i, c: __m128i, d: __m128i) -> u64 {
    let quarter = |v| u64::from(_mm_movemask_epi8(v).cast_unsigned());
    quarter(d) << 48 | quarter(c) << 32 | quarter(b) << 16 | quarter(a)
}

#[inline]
#[target_feature(enable = "sse2")]
pub fn classify(block: &[u8; BLOCK]) -> Masks {
    let (quarters, _) = block.as_chunks::<LANES>();
    let (a, b, c, d) = (load(&quarters[0]), load(&quarters[1]), load(&quarters[2]), load(&quarters[3]));
    Masks {
        quote: bits(is(a, b'"'), is(b, b'"'), is(c, b'"'), is(d, b'"')),
        backslash: bits(is(a, b'\\'), is(b, b'\\'), is(c, b'\\'), is(d, b'\\')),
        operator: bits(operator(a), operator(b), operator(c), operator(d)),
        space: bits(space(a), space(b), space(c), space(d)),
        control: bits(control(a), control(b), control(c), control(d)),
    }
}

/// The place of the first byte that needs attention in a string ([`super::plain`]), or [`LANES`].
#[inline]
#[target_feature(enable = "sse2")]
pub fn first_special(bytes: &[u8; LANES]) -> usize {
    let v = load(bytes);
    let special = either(either(is(v, b'"'), is(v, b'\\')), either(is(v, 0xed), control(v)));
    // The bit after those of the bytes stops the count when there is none.
    (_mm_movemask_epi8(special) | 1 << LANES).trailing_zeros() as usize
}
