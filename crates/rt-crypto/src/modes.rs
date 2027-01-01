//! AES modes: CTR, CBC with PKCS#7 padding, GCM (NIST SP 800-38D) and the wrapping of keys (RFC 3394).

use crate::aes::Aes;
use crate::arch::{GROUP, Way};
use crate::ct::ct_eq;

/// Error of an authenticated or padded decryption: the input is not what the key produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecryptError;

/// Error of a key that cannot be wrapped, or of a wrapped one that is not of the key that opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidWrap;

/// The last 32 bits of a counter.
const LOW: u128 = 0xffff_ffff;
/// The blocks of a group.
const BLOCKS: u128 = (GROUP / 16) as u128;

/// AES-CTR with a 16-byte initial counter block incremented as a 128-bit big-endian number.
pub fn ctr_xor(aes: &Aes, iv: &[u8; 16], data: &mut [u8]) {
    let mut counter = u128::from_be_bytes(*iv);
    let (mut groups, rest) = data.as_chunks_mut::<GROUP>();
    while !groups.is_empty() {
        // The groups count with 32 bits: the one where these come back to zero goes block by block.
        let room = (LOW - (counter & LOW)) / BLOCKS;
        let now = usize::try_from(room).unwrap_or(usize::MAX).clamp(1, groups.len());
        let (now, after) = std::mem::take(&mut groups).split_at_mut(now);
        if room == 0 || !aes.ctr_groups(counter, now) {
            ctr_blocks(aes, counter, now.as_flattened_mut());
        }
        counter = counter.wrapping_add(now.len() as u128 * BLOCKS);
        groups = after;
    }
    ctr_blocks(aes, counter, rest);
}

fn ctr_blocks(aes: &Aes, first: u128, data: &mut [u8]) {
    let mut counter = first;
    for chunk in data.chunks_mut(16) {
        let mut ks = counter.to_be_bytes();
        aes.encrypt_block(&mut ks);
        for (d, k) in chunk.iter_mut().zip(ks) {
            *d ^= k;
        }
        counter = counter.wrapping_add(1);
    }
}

/// AES-CTR whose counter is the last `bits` bits of the block, from 1 to 128, and the rest of the block never changes.
/// The counter goes back to zero after its greatest value: no more than `2^bits` blocks of `data` have a key stream of
/// their own.
///
/// # Panics
///
/// When `bits` is 0 or above 128.
pub fn ctr_xor_bits(aes: &Aes, counter: &[u8; 16], bits: u32, data: &mut [u8]) {
    assert!((1..=128).contains(&bits), "rt-crypto: a counter of {bits} bits");
    let mask = u128::MAX >> (128 - bits);
    let mut block = u128::from_be_bytes(*counter);
    let mut rest = data;
    while !rest.is_empty() {
        // Up to the block where the counter is zero again, it goes as one of 128 bits.
        let until_zero = (mask - (block & mask)).saturating_add(1);
        let until_zero = usize::try_from(until_zero).ok().and_then(|blocks| blocks.checked_mul(16));
        let (before, after) = rest.split_at_mut(until_zero.unwrap_or(usize::MAX).min(rest.len()));
        ctr_xor(aes, &block.to_be_bytes(), before);
        block &= !mask;
        rest = after;
    }
}

/// The value that a wrapped key begins with (RFC 3394, 2.2.3.1).
const WRAP_IV: [u8; 8] = [0xa6; 8];

/// Wraps a key with another (RFC 3394, 2.2.1).
///
/// # Errors
///
/// [`InvalidWrap`] when `key` has not a whole number of blocks of 8 bytes, or has fewer than two.
pub fn wrap_key(aes: &Aes, key: &[u8]) -> Result<Vec<u8>, InvalidWrap> {
    if key.len() < 16 || !key.len().is_multiple_of(8) {
        return Err(InvalidWrap);
    }
    let mut out = [&WRAP_IV[..], key].concat();
    let (first, blocks) = out.split_at_mut(8);
    let mut step = 0u64;
    let mut block = [0u8; 16];
    block[..8].copy_from_slice(first);
    for _ in 0..6 {
        for part in blocks.as_chunks_mut::<8>().0 {
            step += 1;
            block[8..].copy_from_slice(part);
            aes.encrypt_block(&mut block);
            part.copy_from_slice(&block[8..]);
            xor_step(&mut block, step);
        }
    }
    first.copy_from_slice(&block[..8]);
    Ok(out)
}

/// Opens a wrapped key (RFC 3394, 2.2.2).
///
/// # Errors
///
/// [`InvalidWrap`] when `aes` did not wrap it.
pub fn unwrap_key(aes: &Aes, wrapped: &[u8]) -> Result<Vec<u8>, InvalidWrap> {
    if wrapped.len() < 24 || !wrapped.len().is_multiple_of(8) {
        return Err(InvalidWrap);
    }
    let (first, blocks) = wrapped.split_at(8);
    let mut out = blocks.to_vec();
    let mut block = [0u8; 16];
    block[..8].copy_from_slice(first);
    let parts = out.as_chunks_mut::<8>().0;
    let mut step = 6 * u64::try_from(parts.len()).unwrap_or(u64::MAX);
    for _ in 0..6 {
        for part in parts.iter_mut().rev() {
            xor_step(&mut block, step);
            block[8..].copy_from_slice(part);
            aes.decrypt_block(&mut block);
            part.copy_from_slice(&block[8..]);
            step -= 1;
        }
    }
    if ct_eq(&block[..8], &WRAP_IV) {
        return Ok(out);
    }
    out.fill(0);
    std::hint::black_box(&out);
    Err(InvalidWrap)
}

/// Puts the number of a step of the wrapping in the first half of its block.
fn xor_step(block: &mut [u8; 16], step: u64) {
    for (byte, of_step) in block.iter_mut().zip(step.to_be_bytes()) {
        *byte ^= of_step;
    }
}

fn xor_into(dst: &mut [u8; 16], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d ^= s;
    }
}

/// CBC over whole blocks in place; returns the last ciphertext block.
fn cbc_raw(aes: &Aes, iv: &[u8; 16], data: &mut [u8]) -> [u8; 16] {
    let mut prev = *iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        xor_into(&mut prev, chunk);
        aes.encrypt_block(&mut prev);
        chunk.copy_from_slice(&prev);
    }
    prev
}

/// AES-CBC encryption with PKCS#7 padding.
#[must_use]
pub fn cbc_encrypt(aes: &Aes, iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    // The length modulo 16 is its low four bits, so the pad (1 to 16) is computed in bytes.
    let pad = 16 - (plaintext.len().to_le_bytes()[0] & 15);
    let padded = plaintext.len() + usize::from(pad);
    let mut out = Vec::with_capacity(padded);
    out.extend_from_slice(plaintext);
    out.resize(padded, pad);
    cbc_raw(aes, iv, &mut out);
    out
}

/// AES-CBC decryption with PKCS#7 padding. The padding check does not branch on its bytes.
///
/// # Errors
///
/// [`DecryptError`] when the ciphertext is empty, not whole blocks, or its padding is wrong.
pub fn cbc_decrypt(aes: &Aes, iv: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>, DecryptError> {
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
        return Err(DecryptError);
    }
    let mut out = Vec::with_capacity(ciphertext.len());
    let mut prev = *iv;
    for chunk in ciphertext.as_chunks::<16>().0 {
        let mut block = [0u8; 16];
        block.copy_from_slice(chunk);
        aes.decrypt_block(&mut block);
        xor_into(&mut block, &prev);
        out.extend_from_slice(&block);
        prev.copy_from_slice(chunk);
    }
    let last = &out[out.len() - 16..];
    let pad = last[15];
    let mut bad = u32::from(pad.wrapping_sub(1) >= 16);
    for (i, &b) in last.iter().rev().enumerate() {
        let inside = u32::from(i < usize::from(pad));
        bad |= inside & u32::from(b != pad);
    }
    if std::hint::black_box(bad) != 0 {
        return Err(DecryptError);
    }
    let keep = out.len() - usize::from(pad);
    out.resize(keep, 0);
    Ok(out)
}

/// Multiplies in GF(2¹²⁸) with GCM's bit order: with the CPU's carry-less multiplication when
/// there is one, otherwise bit by bit without branching on the operands.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the operands are split into their low and high 64-bit halves"
)]
fn gf128_mul(x: u128, h: u128) -> u128 {
    // Reversing the bits turns GCM's order into the usual one (bit i is the coefficient of xⁱ).
    let (a, b) = (x.reverse_bits(), h.reverse_bits());
    let (a0, a1, b0, b1) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    if let (Some(lo), Some(hi), Some(m0), Some(m1)) = (
        crate::arch::clmul64(a0, b0),
        crate::arch::clmul64(a1, b1),
        crate::arch::clmul64(a0, b1),
        crate::arch::clmul64(a1, b0),
    ) {
        let mid = m0 ^ m1;
        return reduce_gf128(lo ^ (mid << 64), hi ^ (mid >> 64)).reverse_bits();
    }
    gf128_mul_portable(x, h)
}

/// `lo + hi·x¹²⁸` modulo x¹²⁸ + x⁷ + x² + x + 1, in the usual bit order.
fn reduce_gf128(lo: u128, hi: u128) -> u128 {
    let over = (hi >> 127) ^ (hi >> 126) ^ (hi >> 121);
    let folded = hi ^ (hi << 1) ^ (hi << 2) ^ (hi << 7);
    lo ^ folded ^ over ^ (over << 1) ^ (over << 2) ^ (over << 7)
}

fn gf128_mul_portable(x: u128, h: u128) -> u128 {
    const R: u128 = 0xe1 << 120;
    let mut z = 0u128;
    let mut v = h;
    for i in (0..128).rev() {
        let bit = (x >> i) & 1;
        z ^= v & bit.wrapping_neg();
        let lsb = v & 1;
        v = (v >> 1) ^ (R & lsb.wrapping_neg());
    }
    z
}

fn ghash_padded(h: u128, mut acc: u128, data: &[u8]) -> u128 {
    for chunk in data.chunks(16) {
        let mut b = [0u8; 16];
        b[..chunk.len()].copy_from_slice(chunk);
        acc = gf128_mul(acc ^ u128::from_be_bytes(b), h);
    }
    acc
}

/// The least data with which the powers of the key of the hash take less than what the groups save.
const GROUPED: usize = 2 * GROUP;

/// The counter block `blocks` after `counter`: its low 32 bits count and wrap.
fn counted(counter: u128, blocks: usize) -> u128 {
    (counter & !LOW) | ((counter & LOW).wrapping_add(blocks as u128) & LOW)
}

/// Length of the GCM tag.
pub const GCM_TAG_LEN: usize = 16;

/// The most bytes one nonce encrypts with GCM: 2³⁹ − 256 bits (NIST SP 800-38D, section 5.2.1.1), past
/// which the 32-bit block counter would come back to the block that masks the tag.
pub const GCM_MAX_DATA: u64 = ((1 << 32) - 2) * 16;

/// Whether GCM may seal `len` bytes under `nonce`: a nonce of at least one byte and at most
/// [`GCM_MAX_DATA`] bytes.
fn sealable(nonce: &[u8], len: usize) -> bool {
    !nonce.is_empty() && gcm_fits(len).is_ok()
}

/// Whether `len` bytes are within [`GCM_MAX_DATA`].
fn gcm_fits(len: usize) -> Result<(), DecryptError> {
    if len as u64 <= GCM_MAX_DATA { Ok(()) } else { Err(DecryptError) }
}

/// AES-GCM with a 16-byte tag.
#[derive(Clone)]
pub struct AesGcm {
    aes: Aes,
    /// The key of the hash: whoever has it makes tags without the key of the cipher.
    h: u128,
}

impl std::fmt::Debug for AesGcm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AesGcm({:?})", self.aes)
    }
}

impl Drop for AesGcm {
    fn drop(&mut self) {
        self.h = 0;
        std::hint::black_box(&self.h);
    }
}

impl AesGcm {
    /// Builds GCM over an expanded key.
    #[must_use]
    pub fn new(aes: Aes) -> AesGcm {
        let mut h = [0u8; 16];
        aes.encrypt_block(&mut h);
        AesGcm { aes, h: u128::from_be_bytes(h) }
    }

    fn j0(&self, nonce: &[u8]) -> u128 {
        if nonce.len() == 12 {
            let mut b = [0u8; 16];
            b[..12].copy_from_slice(nonce);
            b[15] = 1;
            return u128::from_be_bytes(b);
        }
        let acc = ghash_padded(self.h, 0, nonce);
        gf128_mul(acc ^ ((nonce.len() as u128) * 8), self.h)
    }

    /// GCTR from the block `counter` on: its low 32 bits count the blocks and wrap, the high 96 stay.
    fn gctr(&self, counter: u128, data: &mut [u8]) {
        let (groups, _) = data.as_chunks_mut::<GROUP>();
        let done = if self.aes.ctr_groups(counter, groups) { groups.len() * GROUP } else { 0 };
        self.gctr_blocks(counted(counter, done / 16), &mut data[done..]);
    }

    fn gctr_blocks(&self, counter: u128, data: &mut [u8]) {
        for (at, chunk) in data.chunks_mut(16).enumerate() {
            let mut ks = counted(counter, at).to_be_bytes();
            self.aes.encrypt_block(&mut ks);
            for (d, k) in chunk.iter_mut().zip(ks) {
                *d ^= k;
            }
        }
    }

    /// The hash after `hash` of the groups of `data`, which it encrypts or decrypts, and the bytes that it did.
    fn groups(&self, counter: u128, hash: u128, data: &mut [u8], way: Way) -> (u128, usize) {
        if data.len() < GROUPED || !crate::arch::accelerated() {
            return (hash, 0);
        }
        let mut powers = [self.h; 8];
        for at in 1..powers.len() {
            powers[at] = gf128_mul(powers[at - 1], self.h);
        }
        let (groups, _) = data.as_chunks_mut::<GROUP>();
        match self.aes.gcm_groups(&powers, counter, hash, groups, way) {
            Some(after) => (after, groups.len() * GROUP),
            None => (hash, 0),
        }
    }

    /// Encrypts or decrypts `data` in place, and gives the tag of its encrypted bytes.
    fn run(&self, j0: u128, aad: &[u8], data: &mut [u8], way: Way) -> [u8; 16] {
        let first = counted(j0, 1);
        let lens = ((aad.len() as u128 * 8) << 64) | (data.len() as u128 * 8);
        let (hash, done) = self.groups(first, ghash_padded(self.h, 0, aad), data, way);
        let rest = &mut data[done..];
        let hash = if way == Way::Open { ghash_padded(self.h, hash, rest) } else { hash };
        self.gctr_blocks(counted(first, done / 16), rest);
        let hash = if way == Way::Seal { ghash_padded(self.h, hash, rest) } else { hash };
        let s = gf128_mul(hash ^ lens, self.h);
        let mut ek = j0.to_be_bytes();
        self.aes.encrypt_block(&mut ek);
        (s ^ u128::from_be_bytes(ek)).to_be_bytes()
    }

    /// Encrypts `data` in place and returns the tag. `nonce` must never repeat under one key.
    ///
    /// # Panics
    ///
    /// When `nonce` is empty or `data` is longer than [`GCM_MAX_DATA`].
    pub fn seal_in_place(&self, nonce: &[u8], aad: &[u8], data: &mut [u8]) -> [u8; 16] {
        assert!(
            sealable(nonce, data.len()),
            "GCM needs a nonce of at least one byte and encrypts at most 2^39 - 256 bits with it"
        );
        self.run(self.j0(nonce), aad, data, Way::Seal)
    }

    /// Checks the 16-byte tag and decrypts in place. The data is left untouched when the tag
    /// does not match.
    ///
    /// # Errors
    ///
    /// [`DecryptError`] when `nonce` is empty, `data` is longer than [`GCM_MAX_DATA`] or the tag does not match.
    pub fn open_in_place(
        &self,
        nonce: &[u8],
        aad: &[u8],
        data: &mut [u8],
        tag: &[u8],
    ) -> Result<(), DecryptError> {
        if nonce.is_empty() {
            return Err(DecryptError);
        }
        gcm_fits(data.len())?;
        let j0 = self.j0(nonce);
        let expected = self.run(j0, aad, data, Way::Open);
        if !ct_eq(&expected, tag) {
            // The same key stream again gives back the data as it came.
            self.gctr(counted(j0, 1), data);
            return Err(DecryptError);
        }
        Ok(())
    }

    /// Encrypts and appends the tag.
    ///
    /// # Panics
    ///
    /// As [`Self::seal_in_place`].
    #[must_use]
    pub fn seal(&self, nonce: &[u8], aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
        let mut out = plaintext.to_vec();
        let tag = self.seal_in_place(nonce, aad, &mut out);
        out.extend_from_slice(&tag);
        out
    }

    /// Splits off the tag, checks it and decrypts.
    ///
    /// # Errors
    ///
    /// [`DecryptError`] when `sealed` is shorter than a tag or does not authenticate.
    pub fn open(&self, nonce: &[u8], aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, DecryptError> {
        if sealed.len() < GCM_TAG_LEN {
            return Err(DecryptError);
        }
        let (ct, tag) = sealed.split_at(sealed.len() - GCM_TAG_LEN);
        let mut out = ct.to_vec();
        self.open_in_place(nonce, aad, &mut out, tag)?;
        Ok(out)
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn gcm_refuses_more_data_than_one_nonce_covers() {
        let limit = usize::try_from(GCM_MAX_DATA).expect("a 64-bit target");
        assert_eq!(gcm_fits(limit), Ok(()));
        assert_eq!(gcm_fits(limit + 1), Err(DecryptError));
        assert!(sealable(b"n", limit));
        assert!(!sealable(b"n", limit + 1));
        assert!(!sealable(b"", 0));
    }
}
