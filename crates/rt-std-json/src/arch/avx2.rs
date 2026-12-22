//! The classification of a block with AVX2.

use std::arch::x86_64::{
    __m256i, _mm256_cmpeq_epi8, _mm256_loadu_si256, _mm256_min_epu8, _mm256_movemask_epi8, _mm256_or_si256,
    _mm256_set1_epi8,
};

use crate::scan::{BLOCK, Masks, Walk};

const LANES: usize = 32;

/// [`super::blocks`] compiled for AVX2 with its classification.
#[target_feature(enable = "avx2")]
pub fn walk(text: &[u8], walk: &mut Walk) {
    super::blocks(text, walk, |block| classify(block));
}

#[inline]
#[target_feature(enable = "avx2")]
fn load(bytes: &[u8; LANES]) -> __m256i {
    // SAFETY: the array has the 32 bytes that are read, and the instruction asks for no alignment.
    unsafe { _mm256_loadu_si256(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
fn is(v: __m256i, byte: u8) -> __m256i {
    _mm256_cmpeq_epi8(v, _mm256_set1_epi8(byte.cast_signed()))
}

#[inline]
#[target_feature(enable = "avx2")]
fn either(a: __m256i, b: __m256i) -> __m256i {
    _mm256_or_si256(a, b)
}

#[inline]
#[target_feature(enable = "avx2")]
fn bits(low: __m256i, high: __m256i) -> u64 {
    let half = |v| u64::from(_mm256_movemask_epi8(v).cast_unsigned());
    half(high) << LANES | half(low)
}

#[inline]
#[target_feature(enable = "avx2")]
fn operator(v: __m256i) -> __m256i {
    // The bit 0x20 is what tells `[` from `{` and `]` from `}`.
    let brace = either(v, _mm256_set1_epi8(0x20));
    either(either(is(brace, b'{'), is(brace, b'}')), either(is(v, b':'), is(v, b',')))
}

#[inline]
#[target_feature(enable = "avx2")]
fn space(v: __m256i) -> __m256i {
    either(either(is(v, b' '), is(v, b'\t')), either(is(v, b'\n'), is(v, b'\r')))
}

#[inline]
#[target_feature(enable = "avx2")]
fn control(v: __m256i) -> __m256i {
    _mm256_cmpeq_epi8(_mm256_min_epu8(v, _mm256_set1_epi8(0x1f)), v)
}

#[inline]
#[target_feature(enable = "avx2")]
pub fn classify(block: &[u8; BLOCK]) -> Masks {
    let (halves, _) = block.as_chunks::<LANES>();
    let (a, b) = (load(&halves[0]), load(&halves[1]));
    Masks {
        quote: bits(is(a, b'"'), is(b, b'"')),
        backslash: bits(is(a, b'\\'), is(b, b'\\')),
        operator: bits(operator(a), operator(b)),
        space: bits(space(a), space(b)),
        control: bits(control(a), control(b)),
    }
}
