//! Four inputs at the same time with NEON, translated from `c/blake3_neon.c` of the source.

use core::arch::aarch64::{
    uint8x16_t, uint32x4_t, vaddq_u32, vdupq_n_u32, veorq_u32, vld1q_u8, vqtbl1q_u8, vreinterpretq_u8_u32,
    vreinterpretq_u16_u32, vreinterpretq_u32_u8, vreinterpretq_u32_u16, vreinterpretq_u32_u64, vreinterpretq_u64_u32,
    vrev32q_u16, vshlq_n_u32, vsriq_n_u32, vst1q_u8, vtrn1q_u32, vtrn2q_u32, vzip1q_u64, vzip2q_u64,
};

use crate::{BLOCK_LEN, OUT_LEN};

pub const DEGREE: usize = 4;
type Vector = uint32x4_t;

#[target_feature(enable = "neon")]
#[inline]
fn load_bytes(bytes: &[u8; 16]) -> uint8x16_t {
    // SAFETY: the reference gives 16 readable bytes, and the instruction takes any alignment.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

#[target_feature(enable = "neon")]
#[inline]
fn load(bytes: &[u8; 16]) -> Vector {
    vreinterpretq_u32_u8(load_bytes(bytes))
}

#[target_feature(enable = "neon")]
#[inline]
fn store(value: Vector, bytes: &mut [u8; 16]) {
    // SAFETY: the reference gives 16 writable bytes, and the instruction takes any alignment.
    unsafe { vst1q_u8(bytes.as_mut_ptr(), vreinterpretq_u8_u32(value)) }
}

#[target_feature(enable = "neon")]
#[inline]
fn set1(word: u32) -> Vector {
    vdupq_n_u32(word)
}

#[target_feature(enable = "neon")]
#[inline]
fn add(a: Vector, b: Vector) -> Vector {
    vaddq_u32(a, b)
}

#[target_feature(enable = "neon")]
#[inline]
fn xor(a: Vector, b: Vector) -> Vector {
    veorq_u32(a, b)
}

#[target_feature(enable = "neon")]
#[inline]
fn rot16(x: Vector) -> Vector {
    vreinterpretq_u32_u16(vrev32q_u16(vreinterpretq_u16_u32(x)))
}

#[target_feature(enable = "neon")]
#[inline]
fn rot12(x: Vector) -> Vector {
    vsriq_n_u32::<12>(vshlq_n_u32::<20>(x), x)
}

#[target_feature(enable = "neon")]
#[inline]
fn rot8(x: Vector) -> Vector {
    let order = load_bytes(&[1, 2, 3, 0, 5, 6, 7, 4, 9, 10, 11, 8, 13, 14, 15, 12]);
    vreinterpretq_u32_u8(vqtbl1q_u8(vreinterpretq_u8_u32(x), order))
}

#[target_feature(enable = "neon")]
#[inline]
fn rot7(x: Vector) -> Vector {
    vsriq_n_u32::<7>(vshlq_n_u32::<25>(x), x)
}

/// Swaps the rows and the columns of a square of words.
#[target_feature(enable = "neon")]
#[inline]
fn transpose([a, b, c, d]: [Vector; DEGREE]) -> [Vector; DEGREE] {
    // Rows 0 and 2 of the pairs, and rows 1 and 3.
    let [ab_even, ab_odd] = [vtrn1q_u32(a, b), vtrn2q_u32(a, b)].map(|x| vreinterpretq_u64_u32(x));
    let [cd_even, cd_odd] = [vtrn1q_u32(c, d), vtrn2q_u32(c, d)].map(|x| vreinterpretq_u64_u32(x));
    [vzip1q_u64(ab_even, cd_even), vzip1q_u64(ab_odd, cd_odd), vzip2q_u64(ab_even, cd_even), vzip2q_u64(ab_odd, cd_odd)]
        .map(|x| vreinterpretq_u32_u64(x))
}

square_lanes!("neon");
hash_lanes!("neon");
