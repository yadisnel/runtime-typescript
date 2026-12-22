//! The classification of a block with NEON, which every arm64 processor has.

use std::arch::aarch64::{
    uint8x16_t, vandq_u8, vceqq_u8, vcltq_u8, vdupq_n_u8, vget_lane_u64, vgetq_lane_u64, vld1q_u8, vorrq_u8, vpaddq_u8,
    vreinterpret_u64_u8, vreinterpretq_u16_u8, vreinterpretq_u64_u8, vshrn_n_u16,
};

use super::LANES;
use crate::scan::{BLOCK, Masks, Walk};

/// [`super::blocks`] with the classification of this module.
#[target_feature(enable = "neon")]
pub fn walk(text: &[u8], walk: &mut Walk) {
    super::blocks(text, walk, |block| classify(block));
}

#[inline]
#[target_feature(enable = "neon")]
fn load(bytes: &[u8; LANES]) -> uint8x16_t {
    // SAFETY: the array has the sixteen bytes that are read.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

#[inline]
#[target_feature(enable = "neon")]
fn all(byte: u8) -> uint8x16_t {
    vdupq_n_u8(byte)
}

#[inline]
#[target_feature(enable = "neon")]
fn is(v: uint8x16_t, byte: u8) -> uint8x16_t {
    vceqq_u8(v, all(byte))
}

#[inline]
#[target_feature(enable = "neon")]
fn either(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
    vorrq_u8(a, b)
}

#[inline]
#[target_feature(enable = "neon")]
fn control(v: uint8x16_t) -> uint8x16_t {
    vcltq_u8(v, all(0x20))
}

#[inline]
#[target_feature(enable = "neon")]
fn operator(v: uint8x16_t) -> uint8x16_t {
    // The bit 0x20 is what tells `[` from `{` and `]` from `}`.
    let brace = either(v, all(0x20));
    either(either(is(brace, b'{'), is(brace, b'}')), either(is(v, b':'), is(v, b',')))
}

#[inline]
#[target_feature(enable = "neon")]
fn space(v: uint8x16_t) -> uint8x16_t {
    either(either(is(v, b' '), is(v, b'\t')), either(is(v, b'\n'), is(v, b'\r')))
}

/// One bit for each byte of the four vectors, whose bytes are all ones or all zeros.
#[inline]
#[target_feature(enable = "neon")]
fn bits(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t, d: uint8x16_t) -> u64 {
    let weights = load(&[1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128]);
    let low = vpaddq_u8(vandq_u8(a, weights), vandq_u8(b, weights));
    let high = vpaddq_u8(vandq_u8(c, weights), vandq_u8(d, weights));
    let sum = vpaddq_u8(low, high);
    vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(sum, sum)))
}

#[inline]
#[target_feature(enable = "neon")]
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
#[target_feature(enable = "neon")]
pub fn first_special(bytes: &[u8; LANES]) -> usize {
    let v = load(bytes);
    let special = either(either(is(v, b'"'), is(v, b'\\')), either(is(v, 0xed), control(v)));
    // Four bits for each byte.
    let nibbles = vget_lane_u64::<0>(vreinterpret_u64_u8(vshrn_n_u16::<4>(vreinterpretq_u16_u8(special))));
    nibbles.trailing_zeros() as usize / 4
}
