//! The blocks with SSE4.1 and SSSE3, which it includes. Base64 is the algorithm of Muła and Lemire, "Faster Base64
//! Encoding and Decoding using AVX2 Instructions" (2018), in vectors of 16 bytes.

use std::arch::x86_64::{
    __m128i, _mm_add_epi8, _mm_and_si128, _mm_blendv_epi8, _mm_cmpeq_epi8, _mm_cmpgt_epi8, _mm_loadu_si128,
    _mm_madd_epi16, _mm_maddubs_epi16, _mm_movemask_epi8, _mm_mulhi_epu16, _mm_mullo_epi16, _mm_or_si128,
    _mm_packus_epi16, _mm_set1_epi8, _mm_set1_epi16, _mm_set1_epi32, _mm_setr_epi8, _mm_setr_epi16, _mm_shuffle_epi8,
    _mm_slli_epi64, _mm_srli_epi16, _mm_srli_epi64, _mm_storeu_si128, _mm_sub_epi8, _mm_subs_epu8, _mm_unpackhi_epi8,
    _mm_unpacklo_epi8,
};

use super::blocks;

/// The bytes of a vector.
const LANES: usize = 16;
/// The bit of [`_mm_movemask_epi8`] for every byte.
const EVERY: i32 = 0xffff;

#[inline]
#[target_feature(enable = "sse4.1")]
fn load(bytes: &[u8; LANES]) -> __m128i {
    // SAFETY: the array has the sixteen bytes that are read, and the instruction asks for no alignment.
    unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "sse4.1")]
fn store(to: &mut [u8; LANES], v: __m128i) {
    // SAFETY: the array has the sixteen bytes that are written, and the instruction asks for no alignment.
    unsafe { _mm_storeu_si128(to.as_mut_ptr().cast(), v) }
}

#[inline]
#[target_feature(enable = "sse4.1")]
fn all(byte: u8) -> __m128i {
    _mm_set1_epi8(byte.cast_signed())
}

/// Ones in the bytes of `v` from `first` to `last`, which are ASCII. A byte over 127 is negative and never in the range.
#[inline]
#[target_feature(enable = "sse4.1")]
fn within(v: __m128i, first: u8, last: u8) -> __m128i {
    _mm_and_si128(_mm_cmpgt_epi8(v, all(first - 1)), _mm_cmpgt_epi8(all(last + 1), v))
}

/// Whether every byte is ones.
#[inline]
#[target_feature(enable = "sse4.1")]
fn whole(mask: __m128i) -> bool {
    _mm_movemask_epi8(mask) == EVERY
}

#[target_feature(enable = "sse4.1")]
pub fn encode64(data: &[u8], out: &mut [u8], alphabet: &[u8; 64]) -> usize {
    let offsets = load(&offsets(alphabet));
    4 * blocks(data, out, (12, 16), |from, to: &mut [u8; LANES]| {
        let v = _mm_shuffle_epi8(load(from), _mm_setr_epi8(1, 0, 2, 1, 4, 3, 5, 4, 7, 6, 8, 7, 10, 9, 11, 10));
        let odd = _mm_mulhi_epu16(_mm_and_si128(v, _mm_set1_epi32(0x0fc0_fc00)), _mm_set1_epi32(0x0400_0040));
        let even = _mm_mullo_epi16(_mm_and_si128(v, _mm_set1_epi32(0x003f_03f0)), _mm_set1_epi32(0x0100_0010));
        let values = _mm_or_si128(odd, even);
        // 0 for `a` to `z`, 1 to 12 for the digits and the two signs, 13 for `A` to `Z`.
        let upper = _mm_and_si128(_mm_cmpgt_epi8(all(26), values), all(13));
        let class = _mm_or_si128(_mm_subs_epu8(values, all(51)), upper);
        store(to, _mm_add_epi8(values, _mm_shuffle_epi8(offsets, class)));
        true
    })
}

/// What the code of [`encode64`] adds to a value of each class.
pub fn offsets(alphabet: &[u8; 64]) -> [u8; 16] {
    /// The first value of the class.
    const FIRST: [usize; 14] = [26, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 0];
    std::array::from_fn(|class| {
        FIRST.get(class).map_or(0, |&value| alphabet[value].wrapping_sub(value.to_le_bytes()[0]))
    })
}

#[target_feature(enable = "sse4.1")]
pub fn decode64(text: &[u8], out: &mut [u8], alphabet: &[u8; 64], _: &[u8; 256]) -> usize {
    4 * blocks(text, out, (16, 12), |from, to: &mut [u8; LANES]| {
        let v = load(from);
        let ranges = [(b'A', b'Z', 0), (b'a', b'z', 26), (b'0', b'9', 52)];
        let signs = [(alphabet[62], alphabet[62], 62), (alphabet[63], alphabet[63], 63)];
        let (mut known, mut offset) = (all(0), all(0));
        for (first, last, value) in ranges.into_iter().chain(signs) {
            let mask = within(v, first, last);
            known = _mm_or_si128(known, mask);
            offset = _mm_or_si128(offset, _mm_and_si128(mask, all(first.wrapping_sub(value))));
        }
        if !whole(known) {
            return false;
        }
        let pairs = _mm_maddubs_epi16(_mm_sub_epi8(v, offset), _mm_set1_epi16(0x0140));
        let groups = _mm_madd_epi16(pairs, _mm_set1_epi32(0x0001_1000));
        let order = _mm_setr_epi8(2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, -1, -1, -1, -1);
        store(to, _mm_shuffle_epi8(groups, order));
        true
    })
}

#[target_feature(enable = "sse4.1")]
pub fn encode32(data: &[u8], out: &mut [u8], alphabet: &[u8; 32]) -> usize {
    let (halves, _) = alphabet.as_chunks::<LANES>();
    let (low, high) = (load(&halves[0]), load(&halves[1]));
    // The two bytes with the bits of each character, and what moves those bits to the top.
    let first = _mm_setr_epi8(1, 0, 1, 0, 2, 1, 2, 1, 3, 2, 4, 3, 4, 3, 5, 4);
    let second = _mm_add_epi8(first, all(5));
    let up = _mm_setr_epi16(1, 32, 4, 128, 16, 2, 64, 8);
    let half = |v, order| _mm_srli_epi16::<11>(_mm_mullo_epi16(_mm_shuffle_epi8(v, order), up));
    2 * blocks(data, out, (10, 16), |from, to: &mut [u8; LANES]| {
        let v = load(from);
        let values = _mm_packus_epi16(half(v, first), half(v, second));
        let upper = _mm_cmpgt_epi8(values, all(15));
        store(to, _mm_blendv_epi8(_mm_shuffle_epi8(low, values), _mm_shuffle_epi8(high, values), upper));
        true
    })
}

#[target_feature(enable = "sse4.1")]
pub fn decode32(text: &[u8], out: &mut [u8], values: &[u8; 256]) -> usize {
    // The digits and the upper case letters go from 0x30 to 0x5a.
    let tables = [0x30, 0x40, 0x50].map(|row: u8| {
        let table: [u8; LANES] = std::array::from_fn(|i| values[usize::from(row) + i]);
        (all(row >> 4), load(&table))
    });
    2 * blocks(text, out, (16, 10), |from, to: &mut [u8; LANES]| {
        let v = load(from);
        let v = _mm_sub_epi8(v, _mm_and_si128(within(v, b'a', b'z'), all(b'a' - b'A')));
        let row = _mm_and_si128(_mm_srli_epi16::<4>(v), all(0xf));
        let (mut known, mut value) = (all(0), all(0));
        for (number, table) in tables {
            let mask = _mm_cmpeq_epi8(row, number);
            known = _mm_or_si128(known, mask);
            value = _mm_or_si128(value, _mm_and_si128(mask, _mm_shuffle_epi8(table, v)));
        }
        // A mark has the highest bit, and so is negative.
        if !whole(_mm_and_si128(known, _mm_cmpgt_epi8(value, all(0xff)))) {
            return false;
        }
        let pairs = _mm_maddubs_epi16(value, _mm_set1_epi16(0x0120));
        let fours = _mm_madd_epi16(pairs, _mm_set1_epi32(0x0001_0400));
        let groups = _mm_or_si128(_mm_slli_epi64::<20>(fours), _mm_srli_epi64::<32>(fours));
        let order = _mm_setr_epi8(4, 3, 2, 1, 0, 12, 11, 10, 9, 8, -1, -1, -1, -1, -1, -1);
        store(to, _mm_shuffle_epi8(groups, order));
        true
    })
}

#[target_feature(enable = "sse4.1")]
pub fn encode16(data: &[u8], out: &mut [u8], digits: &[u8; 16]) -> usize {
    let digits = load(digits);
    LANES
        * blocks(data, out, (LANES, 2 * LANES), |from, to: &mut [u8; 2 * LANES]| {
            let v = load(from);
            let high = _mm_shuffle_epi8(digits, _mm_and_si128(_mm_srli_epi16::<4>(v), all(0xf)));
            let low = _mm_shuffle_epi8(digits, _mm_and_si128(v, all(0xf)));
            let (halves, _) = to.as_chunks_mut::<LANES>();
            store(&mut halves[0], _mm_unpacklo_epi8(high, low));
            store(&mut halves[1], _mm_unpackhi_epi8(high, low));
            true
        })
}

#[target_feature(enable = "sse4.1")]
pub fn decode16(text: &[u8], out: &mut [u8], _: &[u8; 256]) -> usize {
    /// What takes a letter to its value.
    const LETTER: u8 = b'a' - 10;
    let pairs = |v| {
        let small = _mm_or_si128(v, all(0x20));
        let (digit, letter) = (within(v, b'0', b'9'), within(small, b'a', b'f'));
        let value = _mm_or_si128(
            _mm_and_si128(digit, _mm_sub_epi8(v, all(b'0'))),
            _mm_and_si128(letter, _mm_sub_epi8(small, all(LETTER))),
        );
        (_mm_or_si128(digit, letter), _mm_maddubs_epi16(value, _mm_set1_epi16(0x0110)))
    };
    LANES
        * blocks(text, out, (2 * LANES, LANES), |from: &[u8; 2 * LANES], to: &mut [u8; LANES]| {
            let (halves, _) = from.as_chunks::<LANES>();
            let ((known, a), (also_known, b)) = (pairs(load(&halves[0])), pairs(load(&halves[1])));
            let good = whole(_mm_and_si128(known, also_known));
            if good {
                store(to, _mm_packus_epi16(a, b));
            }
            good
        })
}
