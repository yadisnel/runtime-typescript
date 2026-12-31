//! Run-time selection between the portable code and the CPU's AES and carry-less multiplication
//! instructions (`ARMv8` `aes` with PMULL, x86-64 AES-NI with PCLMULQDQ).
//!
//! It is the only module of the crate with `unsafe`: the
//! accelerated functions use `#[target_feature]` and are only called after checking that the CPU
//! has those extensions.
#![expect(
    unsafe_code,
    reason = "the instructions of `core::arch`, in the only module that may have it"
)]

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_arch = "aarch64")]
mod aarch64;
#[cfg(target_arch = "aarch64")]
#[path = "aarch64_groups.rs"]
mod groups;
#[cfg(target_arch = "x86_64")]
#[path = "x86_64_groups.rs"]
mod groups;
#[cfg(target_arch = "x86_64")]
mod x86_64;

/// The bytes of the eight blocks that go together.
pub(crate) const GROUP: usize = 128;

/// The expanded key, of which a cipher uses one more than its rounds.
pub(crate) type RoundKeys = [[u8; 16]; 15];

/// What GCM does with the data: its tag is always of the encrypted bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Seal,
    Open,
}

static DETECTED: OnceLock<bool> = OnceLock::new();
static FORCE_PORTABLE: AtomicBool = AtomicBool::new(false);

fn detect() -> bool {
    *DETECTED.get_or_init(|| {
        #[cfg(target_arch = "aarch64")]
        {
            std::arch::is_aarch64_feature_detected!("aes")
        }
        #[cfg(target_arch = "x86_64")]
        {
            std::arch::is_x86_feature_detected!("aes")
                && std::arch::is_x86_feature_detected!("pclmulqdq")
                && std::arch::is_x86_feature_detected!("ssse3")
                && std::arch::is_x86_feature_detected!("sse2")
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        {
            false
        }
    })
}

/// Whether AES and GHASH use the CPU's instructions.
pub fn accelerated() -> bool {
    !FORCE_PORTABLE.load(Ordering::Relaxed) && detect()
}

/// Turns forced portable mode on or off. Only for tests and benchmarks.
#[doc(hidden)]
pub fn force_portable(on: bool) {
    FORCE_PORTABLE.store(on, Ordering::Relaxed);
}

/// Encrypts a block with the expanded round keys; `None` when the CPU path is not available.
pub(crate) fn aes_encrypt(rk: &[[u8; 16]; 15], rounds: usize, block: &mut [u8; 16]) -> bool {
    if !accelerated() {
        return false;
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: `detect` checked the ARMv8 `aes` extension.
    unsafe {
        aarch64::aes_encrypt(rk, rounds, block);
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `detect` checked AES-NI and SSE2.
    unsafe {
        x86_64::aes_encrypt(rk, rounds, block);
    }
    true
}

/// Decrypts a block with the encryption round keys `rk` and the `InvMixColumns` of each, `imc`.
pub(crate) fn aes_decrypt(
    rk: &[[u8; 16]; 15],
    imc: &[[u8; 16]; 15],
    rounds: usize,
    block: &mut [u8; 16],
) -> bool {
    if !accelerated() {
        return false;
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: `detect` checked the ARMv8 `aes` extension.
    unsafe {
        aarch64::aes_decrypt(rk, imc, rounds, block);
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `detect` checked AES-NI and SSE2.
    unsafe {
        x86_64::aes_decrypt(rk, imc, rounds, block);
    }
    true
}

/// The 128-bit carry-less product of two 64-bit polynomials, when the CPU has the instruction.
pub(crate) fn clmul64(a: u64, b: u64) -> Option<u128> {
    if !accelerated() {
        return None;
    }
    #[cfg(target_arch = "aarch64")]
    // SAFETY: `detect` checked the ARMv8 `aes` extension, which includes PMULL.
    return Some(unsafe { aarch64::clmul64(a, b) });
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `detect` checked PCLMULQDQ and SSE2.
    return Some(unsafe { x86_64::clmul64(a, b) });
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    None
}

/// The last four bytes of a counter block, which count.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
fn number_of(counter: [u8; 16]) -> u32 {
    u32::from_be_bytes([counter[12], counter[13], counter[14], counter[15]])
}

/// XORs the key stream from the block `counter` on, whose last 32 bits count and wrap; false when the CPU path is not
/// available.
pub(crate) fn ctr(
    keys: &RoundKeys,
    rounds: usize,
    counter: u128,
    data: &mut [[u8; GROUP]],
) -> bool {
    if !accelerated() {
        return false;
    }
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    // SAFETY: `detect` checked the instructions of AES.
    unsafe {
        groups::ctr(keys, rounds, counter.to_be_bytes(), data);
    }
    true
}

/// As [`ctr`], with the GHASH of the encrypted bytes after `hash`, where `powers` are those of its key from the first
/// to the eighth; `None` when the CPU path is not available.
pub(crate) fn gcm(
    keys: (&RoundKeys, usize),
    powers: &[u128; 8],
    counter: u128,
    hash: u128,
    data: &mut [[u8; GROUP]],
    way: Way,
) -> Option<u128> {
    if !accelerated() {
        return None;
    }
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    // SAFETY: `detect` checked the instructions of AES, the carry-less product and SSSE3.
    return Some(unsafe { groups::gcm(keys, powers, counter.to_be_bytes(), hash, data, way) });
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    None
}

/// The S-box of AES on each byte of `word`, when the CPU has the instruction.
pub(crate) fn sub_word(word: u32) -> Option<u32> {
    if !accelerated() {
        return None;
    }
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    // SAFETY: `detect` checked the instructions of AES.
    return Some(unsafe { groups::sub_word(word) });
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    None
}

/// `InvMixColumns` of a round key, when the CPU has the instruction.
pub(crate) fn inverse_mix(key: &[u8; 16]) -> Option<[u8; 16]> {
    if !accelerated() {
        return None;
    }
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    // SAFETY: `detect` checked the instructions of AES.
    return Some(unsafe { groups::inverse_mix(key) });
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    None
}
