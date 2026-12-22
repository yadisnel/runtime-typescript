//! The blocks with NEON, which every arm64 processor has. Its table instructions take 64 bytes, so the values of the
//! characters are looked up.

use std::arch::aarch64::{
    uint8x16_t, uint8x16x2_t, uint8x16x3_t, uint8x16x4_t, vandq_u8, vandq_u16, vandq_u32, vdupq_n_u8, vdupq_n_u16,
    vdupq_n_u32, veorq_u8, vld1q_s16, vld1q_u8, vld1q_u8_x2, vld1q_u8_x4, vld2q_u8, vld3q_u8, vld4q_u8, vmaxvq_u8,
    vorrq_u8, vorrq_u16, vorrq_u32, vorrq_u64, vqtbl1q_u8, vqtbl2q_u8, vqtbl4q_u8, vqtbx4q_u8, vreinterpretq_u8_u16,
    vreinterpretq_u8_u64, vreinterpretq_u16_u8, vreinterpretq_u32_u16, vreinterpretq_u64_u32, vshlq_n_u8, vshlq_n_u16,
    vshlq_n_u32, vshlq_n_u64, vshlq_u16, vshrq_n_u8, vshrq_n_u16, vshrq_n_u32, vshrq_n_u64, vst1q_u8, vst2q_u8,
    vst3q_u8, vst4q_u8, vuzp1q_u8,
};

use super::blocks;

/// The bytes of a vector.
const LANES: usize = 16;

#[inline]
#[target_feature(enable = "neon")]
fn load(bytes: &[u8; LANES]) -> uint8x16_t {
    // SAFETY: the array has the sixteen bytes that are read.
    unsafe { vld1q_u8(bytes.as_ptr()) }
}

#[inline]
#[target_feature(enable = "neon")]
fn store(to: &mut [u8; LANES], v: uint8x16_t) {
    // SAFETY: the array has the sixteen bytes that are written.
    unsafe { vst1q_u8(to.as_mut_ptr(), v) }
}

#[inline]
#[target_feature(enable = "neon")]
fn load_table(bytes: &[u8; 4 * LANES]) -> uint8x16x4_t {
    // SAFETY: the array has the 64 bytes that are read.
    unsafe { vld1q_u8_x4(bytes.as_ptr()) }
}

/// The values of the characters of ASCII.
struct Values(uint8x16x4_t, uint8x16x4_t);

#[inline]
#[target_feature(enable = "neon")]
fn load_values(values: &[u8; 256]) -> Values {
    let (quarters, _) = values.as_chunks::<64>();
    Values(load_table(&quarters[0]), load_table(&quarters[1]))
}

impl Values {
    /// The value of each character. One without a value gives a byte with the highest bit.
    #[inline]
    #[target_feature(enable = "neon")]
    fn of(&self, v: uint8x16_t) -> uint8x16_t {
        // A place outside the table gives zero in the first instruction and keeps the byte in the second.
        let value = vqtbx4q_u8(vqtbl4q_u8(self.0, v), self.1, veorq_u8(v, vdupq_n_u8(0x40)));
        vorrq_u8(value, vandq_u8(v, vdupq_n_u8(0x80)))
    }
}

/// Whether every byte is a value.
#[inline]
#[target_feature(enable = "neon")]
fn good(v: uint8x16_t) -> bool {
    vmaxvq_u8(v) < 0x80
}

#[target_feature(enable = "neon")]
pub fn encode64(data: &[u8], out: &mut [u8], alphabet: &[u8; 64]) -> usize {
    let alphabet = load_table(alphabet);
    let low = vdupq_n_u8(0x3f);
    LANES
        * blocks(data, out, (3 * LANES, 4 * LANES), |from: &[u8; 3 * LANES], to: &mut [u8; 4 * LANES]| {
            // SAFETY: the array has the 48 bytes that are read.
            let uint8x16x3_t(a, b, c) = unsafe { vld3q_u8(from.as_ptr()) };
            let second = vandq_u8(vorrq_u8(vshlq_n_u8::<4>(a), vshrq_n_u8::<4>(b)), low);
            let third = vandq_u8(vorrq_u8(vshlq_n_u8::<2>(b), vshrq_n_u8::<6>(c)), low);
            let text = uint8x16x4_t(
                vqtbl4q_u8(alphabet, vshrq_n_u8::<2>(a)),
                vqtbl4q_u8(alphabet, second),
                vqtbl4q_u8(alphabet, third),
                vqtbl4q_u8(alphabet, vandq_u8(c, low)),
            );
            // SAFETY: the array has the 64 bytes that are written.
            unsafe { vst4q_u8(to.as_mut_ptr(), text) };
            true
        })
}

#[target_feature(enable = "neon")]
pub fn decode64(text: &[u8], out: &mut [u8], _: &[u8; 64], values: &[u8; 256]) -> usize {
    let values = load_values(values);
    LANES
        * blocks(text, out, (4 * LANES, 3 * LANES), |from: &[u8; 4 * LANES], to: &mut [u8; 3 * LANES]| {
            // SAFETY: the array has the 64 bytes that are read.
            let uint8x16x4_t(a, b, c, d) = unsafe { vld4q_u8(from.as_ptr()) };
            let (a, b, c, d) = (values.of(a), values.of(b), values.of(c), values.of(d));
            if !good(vorrq_u8(vorrq_u8(a, b), vorrq_u8(c, d))) {
                return false;
            }
            let bytes = uint8x16x3_t(
                vorrq_u8(vshlq_n_u8::<2>(a), vshrq_n_u8::<4>(b)),
                vorrq_u8(vshlq_n_u8::<4>(b), vshrq_n_u8::<2>(c)),
                vorrq_u8(vshlq_n_u8::<6>(c), d),
            );
            // SAFETY: the array has the 48 bytes that are written.
            unsafe { vst3q_u8(to.as_mut_ptr(), bytes) };
            true
        })
}

#[target_feature(enable = "neon")]
pub fn encode32(data: &[u8], out: &mut [u8], alphabet: &[u8; 32]) -> usize {
    /// How far the bits of each character are from the top of the two bytes that have them.
    const UP: [i16; 8] = [0, 5, 2, 7, 4, 1, 6, 3];
    // SAFETY: the array has the 32 bytes that are read.
    let alphabet = unsafe { vld1q_u8_x2(alphabet.as_ptr()) };
    // SAFETY: the array has the eight numbers that are read.
    let up = unsafe { vld1q_s16(UP.as_ptr()) };
    let first = load(&[1, 0, 1, 0, 2, 1, 2, 1, 3, 2, 4, 3, 4, 3, 5, 4]);
    let second = load(&[6, 5, 6, 5, 7, 6, 7, 6, 8, 7, 9, 8, 9, 8, 10, 9]);
    let half = |v, order| {
        let pairs = vreinterpretq_u16_u8(vqtbl1q_u8(v, order));
        vreinterpretq_u8_u16(vshrq_n_u16::<11>(vshlq_u16(pairs, up)))
    };
    2 * blocks(data, out, (10, LANES), |from, to: &mut [u8; LANES]| {
        let v = load(from);
        store(to, vqtbl2q_u8(alphabet, vuzp1q_u8(half(v, first), half(v, second))));
        true
    })
}

#[target_feature(enable = "neon")]
pub fn decode32(text: &[u8], out: &mut [u8], values: &[u8; 256]) -> usize {
    let values = load_values(values);
    let order = load(&[4, 3, 2, 1, 0, 12, 11, 10, 9, 8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
    2 * blocks(text, out, (LANES, 10), |from, to: &mut [u8; LANES]| {
        let v = values.of(load(from));
        if !good(v) {
            return false;
        }
        // Two characters, then four, then the eight of a group.
        let v = vreinterpretq_u16_u8(v);
        let v = vorrq_u16(vandq_u16(vshlq_n_u16::<5>(v), vdupq_n_u16(0x3e0)), vshrq_n_u16::<8>(v));
        let v = vreinterpretq_u32_u16(v);
        let v = vorrq_u32(vandq_u32(vshlq_n_u32::<10>(v), vdupq_n_u32(0xf_fc00)), vshrq_n_u32::<16>(v));
        let v = vreinterpretq_u64_u32(v);
        let v = vorrq_u64(vshlq_n_u64::<20>(v), vshrq_n_u64::<32>(v));
        store(to, vqtbl1q_u8(vreinterpretq_u8_u64(v), order));
        true
    })
}

#[target_feature(enable = "neon")]
pub fn encode16(data: &[u8], out: &mut [u8], digits: &[u8; 16]) -> usize {
    let digits = load(digits);
    LANES
        * blocks(data, out, (LANES, 2 * LANES), |from, to: &mut [u8; 2 * LANES]| {
            let v = load(from);
            let high = vqtbl1q_u8(digits, vshrq_n_u8::<4>(v));
            let low = vqtbl1q_u8(digits, vandq_u8(v, vdupq_n_u8(0xf)));
            // SAFETY: the array has the 32 bytes that are written.
            unsafe { vst2q_u8(to.as_mut_ptr(), uint8x16x2_t(high, low)) };
            true
        })
}

#[target_feature(enable = "neon")]
pub fn decode16(text: &[u8], out: &mut [u8], values: &[u8; 256]) -> usize {
    let values = load_values(values);
    LANES
        * blocks(text, out, (2 * LANES, LANES), |from: &[u8; 2 * LANES], to: &mut [u8; LANES]| {
            // SAFETY: the array has the 32 bytes that are read.
            let uint8x16x2_t(high, low) = unsafe { vld2q_u8(from.as_ptr()) };
            let (high, low) = (values.of(high), values.of(low));
            let good = good(vorrq_u8(high, low));
            if good {
                store(to, vorrq_u8(vshlq_n_u8::<4>(high), low));
            }
            good
        })
}
