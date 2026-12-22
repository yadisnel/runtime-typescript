//! Eight inputs at the same time with AVX2, from `src/rust_avx2.rs` of the source.

use core::arch::x86_64::{
    __m256i, _mm256_add_epi32, _mm256_loadu_si256, _mm256_or_si256, _mm256_permute2x128_si256, _mm256_set1_epi32,
    _mm256_slli_epi32, _mm256_srli_epi32, _mm256_storeu_si256, _mm256_unpackhi_epi32, _mm256_unpackhi_epi64,
    _mm256_unpacklo_epi32, _mm256_unpacklo_epi64, _mm256_xor_si256,
};

use crate::{BLOCK_LEN, OUT_LEN};

pub const DEGREE: usize = 8;
type Vector = __m256i;

#[target_feature(enable = "avx2")]
#[inline]
fn load(bytes: &[u8; 32]) -> Vector {
    // SAFETY: the reference gives 32 readable bytes, and the instruction takes any alignment.
    unsafe { _mm256_loadu_si256(bytes.as_ptr().cast()) }
}

#[target_feature(enable = "avx2")]
#[inline]
fn store(value: Vector, bytes: &mut [u8; 32]) {
    // SAFETY: the reference gives 32 writable bytes, and the instruction takes any alignment.
    unsafe { _mm256_storeu_si256(bytes.as_mut_ptr().cast(), value) }
}

#[target_feature(enable = "avx2")]
#[inline]
fn set1(word: u32) -> Vector {
    _mm256_set1_epi32(word.cast_signed())
}

#[target_feature(enable = "avx2")]
#[inline]
fn add(a: Vector, b: Vector) -> Vector {
    _mm256_add_epi32(a, b)
}

#[target_feature(enable = "avx2")]
#[inline]
fn xor(a: Vector, b: Vector) -> Vector {
    _mm256_xor_si256(a, b)
}

#[target_feature(enable = "avx2")]
#[inline]
fn rot16(x: Vector) -> Vector {
    _mm256_or_si256(_mm256_srli_epi32::<16>(x), _mm256_slli_epi32::<16>(x))
}

#[target_feature(enable = "avx2")]
#[inline]
fn rot12(x: Vector) -> Vector {
    _mm256_or_si256(_mm256_srli_epi32::<12>(x), _mm256_slli_epi32::<20>(x))
}

#[target_feature(enable = "avx2")]
#[inline]
fn rot8(x: Vector) -> Vector {
    _mm256_or_si256(_mm256_srli_epi32::<8>(x), _mm256_slli_epi32::<24>(x))
}

#[target_feature(enable = "avx2")]
#[inline]
fn rot7(x: Vector) -> Vector {
    _mm256_or_si256(_mm256_srli_epi32::<7>(x), _mm256_slli_epi32::<25>(x))
}

/// Swaps rows and columns of the two squares of 4 by 4 words that four rows have in their halves.
#[target_feature(enable = "avx2")]
#[inline]
fn transpose_halves([a, b, c, d]: [Vector; 4]) -> [Vector; 4] {
    let (ab_0145, ab_2367) = (_mm256_unpacklo_epi32(a, b), _mm256_unpackhi_epi32(a, b));
    let (cd_0145, cd_2367) = (_mm256_unpacklo_epi32(c, d), _mm256_unpackhi_epi32(c, d));
    [
        _mm256_unpacklo_epi64(ab_0145, cd_0145),
        _mm256_unpackhi_epi64(ab_0145, cd_0145),
        _mm256_unpacklo_epi64(ab_2367, cd_2367),
        _mm256_unpackhi_epi64(ab_2367, cd_2367),
    ]
}

/// Swaps the rows and the columns of a square of words.
#[target_feature(enable = "avx2")]
#[inline]
fn transpose([a, b, c, d, e, f, g, h]: [Vector; DEGREE]) -> [Vector; DEGREE] {
    let (upper, lower) = (transpose_halves([a, b, c, d]), transpose_halves([e, f, g, h]));
    let mut out = [a; DEGREE];
    for i in 0..4 {
        out[i] = _mm256_permute2x128_si256::<0x20>(upper[i], lower[i]);
        out[i + 4] = _mm256_permute2x128_si256::<0x31>(upper[i], lower[i]);
    }
    out
}

/// The words of a block of each input: vector `i` has the word `i` of every input.
#[target_feature(enable = "avx2")]
#[inline]
fn load_message(blocks: &[&[u8; BLOCK_LEN]; DEGREE]) -> [Vector; 16] {
    let mut out = [set1(0); 16];
    for (half, rows) in out.as_chunks_mut::<DEGREE>().0.iter_mut().enumerate() {
        *rows = transpose(blocks.map(|block| load(&block.as_chunks().0[half])));
    }
    out
}

/// Writes the chaining values, whose word `i` is in vector `i`.
#[target_feature(enable = "avx2")]
#[inline]
fn store_values(h: [Vector; 8], out: &mut [u8; DEGREE * OUT_LEN]) {
    for (value, out) in transpose(h).into_iter().zip(out.as_chunks_mut().0) {
        store(value, out);
    }
}

hash_lanes!("avx2");
