//! Base64 with AVX2: the algorithm of [`super::sse41`] in vectors of 32 bytes. The other formats use that module.

use std::arch::x86_64::{
    __m256i, _mm256_add_epi8, _mm256_and_si256, _mm256_cmpgt_epi8, _mm256_loadu_si256, _mm256_madd_epi16,
    _mm256_maddubs_epi16, _mm256_movemask_epi8, _mm256_mulhi_epu16, _mm256_mullo_epi16, _mm256_or_si256,
    _mm256_permutevar8x32_epi32, _mm256_set1_epi8, _mm256_set1_epi16, _mm256_set1_epi32, _mm256_setr_epi8,
    _mm256_setr_epi32, _mm256_shuffle_epi8, _mm256_storeu_si256, _mm256_sub_epi8, _mm256_subs_epu8,
};

use super::{blocks, sse41};

/// The bytes of a vector.
const LANES: usize = 32;

#[inline]
#[target_feature(enable = "avx2")]
fn load(bytes: &[u8; LANES]) -> __m256i {
    // SAFETY: the array has the 32 bytes that are read, and the instruction asks for no alignment.
    unsafe { _mm256_loadu_si256(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "avx2")]
fn store(to: &mut [u8; LANES], v: __m256i) {
    // SAFETY: the array has the 32 bytes that are written, and the instruction asks for no alignment.
    unsafe { _mm256_storeu_si256(to.as_mut_ptr().cast(), v) }
}

#[inline]
#[target_feature(enable = "avx2")]
fn all(byte: u8) -> __m256i {
    _mm256_set1_epi8(byte.cast_signed())
}

/// Ones in the bytes of `v` from `first` to `last`, which are ASCII.
#[inline]
#[target_feature(enable = "avx2")]
fn within(v: __m256i, first: u8, last: u8) -> __m256i {
    _mm256_and_si256(_mm256_cmpgt_epi8(v, all(first - 1)), _mm256_cmpgt_epi8(all(last + 1), v))
}

#[target_feature(enable = "avx2")]
pub fn encode64(data: &[u8], out: &mut [u8], alphabet: &[u8; 64]) -> usize {
    let half = sse41::offsets(alphabet);
    let offsets = load(&std::array::from_fn(|i| half[i % half.len()]));
    // Twelve bytes in each half of the vector.
    let spread = _mm256_setr_epi32(0, 1, 2, 3, 3, 4, 5, 6);
    let order = _mm256_setr_epi8(
        1, 0, 2, 1, 4, 3, 5, 4, 7, 6, 8, 7, 10, 9, 11, 10, 1, 0, 2, 1, 4, 3, 5, 4, 7, 6, 8, 7, 10, 9, 11, 10,
    );
    8 * blocks(data, out, (24, LANES), |from, to: &mut [u8; LANES]| {
        let v = _mm256_shuffle_epi8(_mm256_permutevar8x32_epi32(load(from), spread), order);
        let odd =
            _mm256_mulhi_epu16(_mm256_and_si256(v, _mm256_set1_epi32(0x0fc0_fc00)), _mm256_set1_epi32(0x0400_0040));
        let even =
            _mm256_mullo_epi16(_mm256_and_si256(v, _mm256_set1_epi32(0x003f_03f0)), _mm256_set1_epi32(0x0100_0010));
        let values = _mm256_or_si256(odd, even);
        let upper = _mm256_and_si256(_mm256_cmpgt_epi8(all(26), values), all(13));
        let class = _mm256_or_si256(_mm256_subs_epu8(values, all(51)), upper);
        store(to, _mm256_add_epi8(values, _mm256_shuffle_epi8(offsets, class)));
        true
    })
}

#[target_feature(enable = "avx2")]
pub fn decode64(text: &[u8], out: &mut [u8], alphabet: &[u8; 64], _: &[u8; 256]) -> usize {
    let order = _mm256_setr_epi8(
        2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, -1, -1, -1, -1, 2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, -1, -1, -1, -1,
    );
    8 * blocks(text, out, (LANES, 24), |from, to: &mut [u8; LANES]| {
        let v = load(from);
        let ranges = [(b'A', b'Z', 0), (b'a', b'z', 26), (b'0', b'9', 52)];
        let signs = [(alphabet[62], alphabet[62], 62), (alphabet[63], alphabet[63], 63)];
        let (mut known, mut offset) = (all(0), all(0));
        for (first, last, value) in ranges.into_iter().chain(signs) {
            let mask = within(v, first, last);
            known = _mm256_or_si256(known, mask);
            offset = _mm256_or_si256(offset, _mm256_and_si256(mask, all(first.wrapping_sub(value))));
        }
        if _mm256_movemask_epi8(known) != -1 {
            return false;
        }
        let pairs = _mm256_maddubs_epi16(_mm256_sub_epi8(v, offset), _mm256_set1_epi16(0x0140));
        let groups = _mm256_shuffle_epi8(_mm256_madd_epi16(pairs, _mm256_set1_epi32(0x0001_1000)), order);
        store(to, _mm256_permutevar8x32_epi32(groups, _mm256_setr_epi32(0, 1, 2, 4, 5, 6, 3, 7)));
        true
    })
}
