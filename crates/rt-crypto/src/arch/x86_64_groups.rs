//! CTR and GCM over groups of eight blocks, with AES-NI and PCLMULQDQ. The instructions of a block wait for each
//! other, and those of eight blocks do not.

use core::arch::x86_64::{
    __m128i, _mm_aesenc_si128, _mm_aesenclast_si128, _mm_aesimc_si128, _mm_aeskeygenassist_si128,
    _mm_clmulepi64_si128, _mm_cvtsi128_si32, _mm_loadu_si128, _mm_set_epi8, _mm_set1_epi32,
    _mm_setzero_si128, _mm_shuffle_epi8, _mm_shuffle_epi32, _mm_storeu_si128, _mm_xor_si128,
};

use super::{GROUP, RoundKeys, Way};

type Eight = [__m128i; 8];

/// x¹²⁸ + x¹²⁷ + x¹²⁶ + x¹²¹ + 1 without its first term: the polynomial of the field with its bits in the other order.
const FIELD: u128 = 0xc200_0000_0000_0000_0000_0000_0000_0001;
/// The order of the words that swaps the halves of a register.
const HALVES: i32 = 0x4e;

#[inline]
#[target_feature(enable = "sse2")]
fn load(bytes: &[u8; 16]) -> __m128i {
    // SAFETY: 16 readable bytes, at any address.
    unsafe { _mm_loadu_si128(bytes.as_ptr().cast()) }
}

#[inline]
#[target_feature(enable = "sse2")]
fn stored(value: __m128i) -> [u8; 16] {
    let mut out = [0; 16];
    // SAFETY: 16 writable bytes, at any address.
    unsafe { _mm_storeu_si128(out.as_mut_ptr().cast(), value) };
    out
}

#[inline]
#[target_feature(enable = "sse2")]
fn load_group(group: &[u8; GROUP]) -> Eight {
    let (blocks, _) = group.as_chunks::<16>();
    std::array::from_fn(|at| load(&blocks[at]))
}

/// Writes `group` with `masks` over it.
#[inline]
#[target_feature(enable = "sse2")]
fn cover(group: &mut [u8; GROUP], masks: &Eight) {
    for (block, mask) in group.as_chunks_mut::<16>().0.iter_mut().zip(masks) {
        *block = stored(_mm_xor_si128(load(block), *mask));
    }
}

/// `counter` with `number` in its last four bytes.
fn with_number(counter: [u8; 16], number: u32) -> [u8; 16] {
    let mut block = counter;
    block[12..].copy_from_slice(&number.to_be_bytes());
    block
}

/// The key stream of the eight blocks from `counter` on, whose last four bytes count from `first`.
#[inline]
#[target_feature(enable = "aes,sse2")]
fn stream(keys: &[__m128i; 15], rounds: usize, counter: [u8; 16], first: u32) -> Eight {
    let mut number = first;
    let mut blocks: Eight = [keys[0]; 8];
    for block in &mut blocks {
        *block = _mm_xor_si128(load(&with_number(counter, number)), keys[0]);
        number = number.wrapping_add(1);
    }
    for key in &keys[1..rounds] {
        for block in &mut blocks {
            *block = _mm_aesenc_si128(*block, *key);
        }
    }
    for block in &mut blocks {
        *block = _mm_aesenclast_si128(*block, keys[rounds]);
    }
    blocks
}

/// `h` times x in the field: a product of numbers with their bits in the other order lacks one place.
fn doubled(h: u128) -> u128 {
    (h << 1) ^ (FIELD & (h >> 127).wrapping_neg())
}

/// GHASH of a group after `hash`. `powers` go from the eighth to the first, each one [`doubled`].
#[inline]
#[target_feature(enable = "pclmulqdq,ssse3,sse2")]
fn hashed(powers: &Eight, hash: __m128i, group: &Eight) -> __m128i {
    let order = _mm_set_epi8(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let folded = |x: __m128i| _mm_xor_si128(x, _mm_shuffle_epi32::<HALVES>(x));
    let zero = _mm_setzero_si128();
    let (mut bottom, mut middle, mut top) = (zero, zero, zero);
    let mut before = hash;
    for (block, power) in group.iter().zip(powers) {
        let block = _mm_xor_si128(_mm_shuffle_epi8(*block, order), before);
        bottom = _mm_xor_si128(bottom, _mm_clmulepi64_si128::<0x00>(block, *power));
        top = _mm_xor_si128(top, _mm_clmulepi64_si128::<0x11>(block, *power));
        middle = _mm_xor_si128(middle, _mm_clmulepi64_si128::<0x00>(folded(block), folded(*power)));
        before = zero;
    }
    let middle = _mm_xor_si128(middle, _mm_xor_si128(bottom, top));
    let field = load(&FIELD.to_le_bytes());
    // The lowest quarter goes to the two in the middle, and then the next one goes to the top half.
    let raised = |x: __m128i| {
        _mm_xor_si128(_mm_shuffle_epi32::<HALVES>(x), _mm_clmulepi64_si128::<0x10>(x, field))
    };
    let middle = _mm_xor_si128(middle, raised(bottom));
    _mm_xor_si128(top, raised(middle))
}

/// # Safety
/// The CPU must have AES-NI and SSE2.
#[target_feature(enable = "aes,sse2")]
pub(super) unsafe fn ctr(
    round_keys: &RoundKeys,
    rounds: usize,
    counter: [u8; 16],
    data: &mut [[u8; GROUP]],
) {
    let keys: [__m128i; 15] = std::array::from_fn(|at| load(&round_keys[at]));
    let mut number = super::number_of(counter);
    for group in data {
        cover(group, &stream(&keys, rounds, counter, number));
        number = number.wrapping_add(8);
    }
}

/// # Safety
/// The CPU must have AES-NI, PCLMULQDQ and SSSE3.
#[target_feature(enable = "aes,pclmulqdq,ssse3,sse2")]
pub(super) unsafe fn gcm(
    (round_keys, rounds): (&RoundKeys, usize),
    powers: &[u128; 8],
    counter: [u8; 16],
    hash: u128,
    data: &mut [[u8; GROUP]],
    way: Way,
) -> u128 {
    let keys: [__m128i; 15] = std::array::from_fn(|at| load(&round_keys[at]));
    let powers: Eight = std::array::from_fn(|at| load(&doubled(powers[7 - at]).to_le_bytes()));
    let mut hash = load(&hash.to_le_bytes());
    let mut number = super::number_of(counter);
    for group in data {
        let masks = stream(&keys, rounds, counter, number);
        if way == Way::Open {
            hash = hashed(&powers, hash, &load_group(group));
        }
        cover(group, &masks);
        if way == Way::Seal {
            hash = hashed(&powers, hash, &load_group(group));
        }
        number = number.wrapping_add(8);
    }
    u128::from_le_bytes(stored(hash))
}

/// The S-box of AES on each byte of `word`.
///
/// # Safety
/// The CPU must have AES-NI and SSE2.
#[target_feature(enable = "aes,sse2")]
pub(super) unsafe fn sub_word(word: u32) -> u32 {
    let words = _mm_set1_epi32(word.cast_signed());
    _mm_cvtsi128_si32(_mm_aeskeygenassist_si128::<0>(words)).cast_unsigned()
}

/// `InvMixColumns` of a round key.
///
/// # Safety
/// The CPU must have AES-NI and SSE2.
#[target_feature(enable = "aes,sse2")]
pub(super) unsafe fn inverse_mix(key: &[u8; 16]) -> [u8; 16] {
    stored(_mm_aesimc_si128(load(key)))
}
