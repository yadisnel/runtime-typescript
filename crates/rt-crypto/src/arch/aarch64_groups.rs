//! CTR and GCM over groups of eight blocks, with the `ARMv8` cryptographic extension. The instructions of a block
//! wait for each other, and those of eight blocks do not.

use core::arch::aarch64::{
    poly64x2_t, uint8x16_t, vaeseq_u8, vaesimcq_u8, vaesmcq_u8, vdupq_n_u8, vdupq_n_u32, veorq_u8,
    vextq_u8, vgetq_lane_p64, vgetq_lane_u32, vld1q_u8, vmull_high_p64, vmull_p64, vrbitq_u8,
    vreinterpretq_p64_u8, vreinterpretq_u8_p128, vreinterpretq_u8_u32, vreinterpretq_u32_u8,
    vsetq_lane_u32, vst1q_u8,
};

use super::{GROUP, RoundKeys, Way};

type Eight = [uint8x16_t; 8];

/// x¹²⁸ is x⁷ + x² + x + 1 in the field, twice: the instructions take either half.
const FOLD: [u8; 16] = 0x87_0000_0000_0000_0087_u128.to_le_bytes();

#[inline]
#[target_feature(enable = "aes")]
fn load(bytes: &[u8; 16]) -> uint8x16_t {
    // SAFETY: 16 readable bytes.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

#[inline]
#[target_feature(enable = "aes")]
fn stored(value: uint8x16_t) -> [u8; 16] {
    let mut out = [0; 16];
    // SAFETY: 16 writable bytes.
    unsafe { vst1q_u8(out.as_mut_ptr(), value) };
    out
}

#[inline]
#[target_feature(enable = "aes")]
fn load_group(group: &[u8; GROUP]) -> Eight {
    let (blocks, _) = group.as_chunks::<16>();
    std::array::from_fn(|at| load(&blocks[at]))
}

/// Writes `group` with `masks` over it.
#[inline]
#[target_feature(enable = "aes")]
fn cover(group: &mut [u8; GROUP], masks: &Eight) {
    for (block, mask) in group.as_chunks_mut::<16>().0.iter_mut().zip(masks) {
        *block = stored(veorq_u8(load(block), *mask));
    }
}

/// The key stream of the eight blocks from `counter` on, whose last four bytes count from `first`.
#[inline]
#[target_feature(enable = "aes")]
fn stream(keys: &[uint8x16_t; 15], rounds: usize, counter: uint8x16_t, first: u32) -> Eight {
    let words = vreinterpretq_u32_u8(counter);
    let mut number = first;
    let mut blocks: Eight = [counter; 8];
    for block in &mut blocks {
        *block = vreinterpretq_u8_u32(vsetq_lane_u32::<3>(number.to_be(), words));
        number = number.wrapping_add(1);
    }
    for key in &keys[..rounds - 1] {
        for block in &mut blocks {
            *block = vaesmcq_u8(vaeseq_u8(*block, *key));
        }
    }
    for block in &mut blocks {
        *block = veorq_u8(vaeseq_u8(*block, keys[rounds - 1]), keys[rounds]);
    }
    blocks
}

/// The two halves of a product and what is between them, by Karatsuba.
#[inline]
#[target_feature(enable = "aes")]
fn product(a: uint8x16_t, b: uint8x16_t) -> [uint8x16_t; 3] {
    let low = |x: poly64x2_t| vgetq_lane_p64::<0>(x);
    let folded = |x: uint8x16_t| vreinterpretq_p64_u8(veorq_u8(x, vextq_u8::<8>(x, x)));
    let (x, y) = (vreinterpretq_p64_u8(a), vreinterpretq_p64_u8(b));
    let bottom = vreinterpretq_u8_p128(vmull_p64(low(x), low(y)));
    let top = vreinterpretq_u8_p128(vmull_high_p64(x, y));
    let both = vreinterpretq_u8_p128(vmull_p64(low(folded(a)), low(folded(b))));
    [bottom, veorq_u8(both, veorq_u8(bottom, top)), top]
}

/// GHASH of a group after `hash`, whose bytes have their bits in the usual order. `powers` go from the eighth to the
/// first.
#[inline]
#[target_feature(enable = "aes")]
fn hashed(powers: &Eight, hash: uint8x16_t, group: &Eight) -> uint8x16_t {
    let zero = vdupq_n_u8(0);
    let mut sum = [zero; 3];
    let mut before = hash;
    for (block, power) in group.iter().zip(powers) {
        let parts = product(veorq_u8(vrbitq_u8(*block), before), *power);
        for (sum, part) in sum.iter_mut().zip(parts) {
            *sum = veorq_u8(*sum, part);
        }
        before = zero;
    }
    let [bottom, middle, top] = sum;
    let fold = vreinterpretq_p64_u8(load(&FOLD));
    // The top quarter goes to the two in the middle, and then the quarter over the bottom half goes to that half.
    let last = vmull_high_p64(vreinterpretq_p64_u8(top), fold);
    let middle = veorq_u8(middle, vreinterpretq_u8_p128(last));
    let over = vreinterpretq_p64_u8(veorq_u8(top, vextq_u8::<8>(middle, zero)));
    let bottom = veorq_u8(bottom, vextq_u8::<8>(zero, middle));
    let next = vmull_p64(vgetq_lane_p64::<0>(over), vgetq_lane_p64::<0>(fold));
    veorq_u8(bottom, vreinterpretq_u8_p128(next))
}

/// # Safety
/// The CPU must have the `aes` extension.
#[target_feature(enable = "aes")]
pub(super) unsafe fn ctr(
    round_keys: &RoundKeys,
    rounds: usize,
    counter: [u8; 16],
    data: &mut [[u8; GROUP]],
) {
    let keys: [uint8x16_t; 15] = std::array::from_fn(|at| load(&round_keys[at]));
    let mut number = super::number_of(counter);
    for group in data {
        cover(group, &stream(&keys, rounds, load(&counter), number));
        number = number.wrapping_add(8);
    }
}

/// # Safety
/// The CPU must have the `aes` extension (PMULL is part of it).
#[target_feature(enable = "aes")]
pub(super) unsafe fn gcm(
    (round_keys, rounds): (&RoundKeys, usize),
    powers: &[u128; 8],
    counter: [u8; 16],
    hash: u128,
    data: &mut [[u8; GROUP]],
    way: Way,
) -> u128 {
    let keys: [uint8x16_t; 15] = std::array::from_fn(|at| load(&round_keys[at]));
    let powers: Eight =
        std::array::from_fn(|at| load(&powers[7 - at].reverse_bits().to_le_bytes()));
    let mut hash = load(&hash.reverse_bits().to_le_bytes());
    let mut number = super::number_of(counter);
    for group in data {
        let masks = stream(&keys, rounds, load(&counter), number);
        if way == Way::Open {
            hash = hashed(&powers, hash, &load_group(group));
        }
        cover(group, &masks);
        if way == Way::Seal {
            hash = hashed(&powers, hash, &load_group(group));
        }
        number = number.wrapping_add(8);
    }
    u128::from_le_bytes(stored(hash)).reverse_bits()
}

/// The S-box of AES on each byte of `word`.
///
/// # Safety
/// The CPU must have the `aes` extension.
#[target_feature(enable = "aes")]
pub(super) unsafe fn sub_word(word: u32) -> u32 {
    // The instruction also moves the rows, which are the same in the four columns.
    let columns = vreinterpretq_u8_u32(vdupq_n_u32(word));
    vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vaeseq_u8(columns, vdupq_n_u8(0))))
}

/// `InvMixColumns` of a round key.
///
/// # Safety
/// The CPU must have the `aes` extension.
#[target_feature(enable = "aes")]
pub(super) unsafe fn inverse_mix(key: &[u8; 16]) -> [u8; 16] {
    stored(vaesimcq_u8(load(key)))
}
