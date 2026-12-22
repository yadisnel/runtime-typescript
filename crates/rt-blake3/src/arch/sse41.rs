//! A block, or four inputs at the same time, with SSE4.1, from `src/rust_sse41.rs` of the source.

use core::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_blend_epi16, _mm_castps_si128, _mm_castsi128_ps, _mm_loadu_si128, _mm_or_si128,
    _mm_set1_epi32, _mm_setr_epi32, _mm_shuffle_epi32, _mm_shuffle_ps, _mm_slli_epi32, _mm_srli_epi32,
    _mm_storeu_si128, _mm_unpackhi_epi32, _mm_unpackhi_epi64, _mm_unpacklo_epi32, _mm_unpacklo_epi64, _mm_xor_si128,
};

use crate::{BLOCK_LEN, Block, CvWords, IV, OUT_LEN, counter_words};

pub const DEGREE: usize = 4;
type Vector = __m128i;

#[target_feature(enable = "sse4.1")]
#[inline]
fn load(bytes: &[u8; 16]) -> Vector {
    // SAFETY: the reference gives 16 readable bytes, and the instruction takes any alignment.
    unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) }
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn store(value: Vector, bytes: &mut [u8; 16]) {
    // SAFETY: the reference gives 16 writable bytes, and the instruction takes any alignment.
    unsafe { _mm_storeu_si128(bytes.as_mut_ptr().cast(), value) }
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn set1(word: u32) -> Vector {
    _mm_set1_epi32(word.cast_signed())
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn set4(words: [u32; 4]) -> Vector {
    let [a, b, c, d] = words.map(u32::cast_signed);
    _mm_setr_epi32(a, b, c, d)
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn add(a: Vector, b: Vector) -> Vector {
    _mm_add_epi32(a, b)
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn xor(a: Vector, b: Vector) -> Vector {
    _mm_xor_si128(a, b)
}

// The source measured the rotations with two shifts to be faster than those with a shuffle on recent processors.

#[target_feature(enable = "sse4.1")]
#[inline]
fn rot16(x: Vector) -> Vector {
    _mm_or_si128(_mm_srli_epi32::<16>(x), _mm_slli_epi32::<16>(x))
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn rot12(x: Vector) -> Vector {
    _mm_or_si128(_mm_srli_epi32::<12>(x), _mm_slli_epi32::<20>(x))
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn rot8(x: Vector) -> Vector {
    _mm_or_si128(_mm_srli_epi32::<8>(x), _mm_slli_epi32::<24>(x))
}

#[target_feature(enable = "sse4.1")]
#[inline]
fn rot7(x: Vector) -> Vector {
    _mm_or_si128(_mm_srli_epi32::<7>(x), _mm_slli_epi32::<25>(x))
}

/// The constant of a shuffle that takes the lanes `w`, `x`, `y` and `z`, from the lowest.
const fn lanes(z: i32, y: i32, x: i32, w: i32) -> i32 {
    (z << 6) | (y << 4) | (x << 2) | w
}

/// Two lanes of `a` and two of `b`.
#[target_feature(enable = "sse4.1")]
#[inline]
fn shuffle2<const LANES: i32>(a: Vector, b: Vector) -> Vector {
    _mm_castps_si128(_mm_shuffle_ps::<LANES>(_mm_castsi128_ps(a), _mm_castsi128_ps(b)))
}

/// Both halves of the mixing function on the four columns, one in each lane of the rows.
#[target_feature(enable = "sse4.1")]
#[inline]
fn mix_rows([mut a, mut b, mut c, mut d]: [Vector; 4], x: Vector, y: Vector) -> [Vector; 4] {
    a = add(add(a, x), b);
    d = rot16(xor(d, a));
    c = add(c, d);
    b = rot12(xor(b, c));
    a = add(add(a, y), b);
    d = rot8(xor(d, a));
    c = add(c, d);
    b = rot7(xor(b, c));
    [a, b, c, d]
}

/// A round. `m` has the words for the columns and for the diagonals, in the order the lanes take them. The row `b`
/// stays and the other three turn, so the diagonals start one lane later.
#[target_feature(enable = "sse4.1")]
#[inline]
fn round(rows: [Vector; 4], m: [Vector; 4]) -> [Vector; 4] {
    let [a, b, c, d] = mix_rows(rows, m[0], m[1]);
    let a = _mm_shuffle_epi32::<{ lanes(2, 1, 0, 3) }>(a);
    let d = _mm_shuffle_epi32::<{ lanes(1, 0, 3, 2) }>(d);
    let c = _mm_shuffle_epi32::<{ lanes(0, 3, 2, 1) }>(c);
    let [a, b, c, d] = mix_rows([a, b, c, d], m[2], m[3]);
    let a = _mm_shuffle_epi32::<{ lanes(0, 3, 2, 1) }>(a);
    let d = _mm_shuffle_epi32::<{ lanes(1, 0, 3, 2) }>(d);
    let c = _mm_shuffle_epi32::<{ lanes(2, 1, 0, 3) }>(c);
    [a, b, c, d]
}

/// The words of the first round, from the order of the block to that of the lanes.
#[target_feature(enable = "sse4.1")]
#[inline]
fn first_words(m: [Vector; 4]) -> [Vector; 4] {
    let t2 = shuffle2::<{ lanes(2, 0, 2, 0) }>(m[2], m[3]);
    let t3 = shuffle2::<{ lanes(3, 1, 3, 1) }>(m[2], m[3]);
    [
        shuffle2::<{ lanes(2, 0, 2, 0) }>(m[0], m[1]),
        shuffle2::<{ lanes(3, 1, 3, 1) }>(m[0], m[1]),
        _mm_shuffle_epi32::<{ lanes(2, 1, 0, 3) }>(t2),
        _mm_shuffle_epi32::<{ lanes(2, 1, 0, 3) }>(t3),
    ]
}

/// The words of a round from those of the one before.
#[target_feature(enable = "sse4.1")]
#[inline]
fn next_words(m: [Vector; 4]) -> [Vector; 4] {
    let t0 = shuffle2::<{ lanes(3, 1, 1, 2) }>(m[0], m[1]);
    let t1 = shuffle2::<{ lanes(3, 3, 2, 2) }>(m[2], m[3]);
    let t2 = _mm_blend_epi16::<0xC0>(_mm_unpacklo_epi64(m[3], m[1]), m[2]);
    let t3 = _mm_unpacklo_epi32(m[2], _mm_unpackhi_epi32(m[1], m[3]));
    [
        _mm_shuffle_epi32::<{ lanes(0, 3, 2, 1) }>(t0),
        _mm_blend_epi16::<0xCC>(_mm_shuffle_epi32::<{ lanes(0, 0, 3, 3) }>(m[0]), t1),
        _mm_shuffle_epi32::<{ lanes(1, 3, 2, 0) }>(t2),
        _mm_shuffle_epi32::<{ lanes(0, 1, 3, 2) }>(t3),
    ]
}

/// The 16 words of output; the first eight are the chaining value.
#[target_feature(enable = "sse4.1")]
pub fn compress(cv: &CvWords, block: Block<'_>) -> [u32; 16] {
    let [first, second] = [set4([cv[0], cv[1], cv[2], cv[3]]), set4([cv[4], cv[5], cv[6], cv[7]])];
    let [low, high] = counter_words(block.counter);
    let mut rows = [
        first,
        second,
        set4([IV[0], IV[1], IV[2], IV[3]]),
        set4([low, high, u32::from(block.len), u32::from(block.flags)]),
    ];
    let quarters = block.bytes.as_chunks().0;
    let mut m = first_words([load(&quarters[0]), load(&quarters[1]), load(&quarters[2]), load(&quarters[3])]);
    rows = round(rows, m);
    for _ in 1..7 {
        m = next_words(m);
        rows = round(rows, m);
    }
    let [a, b, c, d] = rows;
    let mut bytes = [0; BLOCK_LEN];
    for (value, out) in [xor(a, c), xor(b, d), xor(c, first), xor(d, second)].into_iter().zip(bytes.as_chunks_mut().0) {
        store(value, out);
    }
    let mut out = [0; 16];
    for (word, bytes) in out.iter_mut().zip(bytes.as_chunks().0) {
        *word = u32::from_le_bytes(*bytes);
    }
    out
}

/// Swaps the rows and the columns of a square of words.
#[target_feature(enable = "sse4.1")]
#[inline]
fn transpose([a, b, c, d]: [Vector; DEGREE]) -> [Vector; DEGREE] {
    let (ab_01, ab_23) = (_mm_unpacklo_epi32(a, b), _mm_unpackhi_epi32(a, b));
    let (cd_01, cd_23) = (_mm_unpacklo_epi32(c, d), _mm_unpackhi_epi32(c, d));
    [
        _mm_unpacklo_epi64(ab_01, cd_01),
        _mm_unpackhi_epi64(ab_01, cd_01),
        _mm_unpacklo_epi64(ab_23, cd_23),
        _mm_unpackhi_epi64(ab_23, cd_23),
    ]
}

square_lanes!("sse4.1");
hash_lanes!("sse4.1");
