//! RSAES-OAEP (RFC 8017, section 7.1).

use super::{RsaError, RsaPrivateKey, RsaPublicKey, ct_lt, mgf1_xor};
use crate::bigint;
use crate::ct::{ct_eq, is_zero64, select64};
use crate::digest::HashAlgorithm;

/// The hash functions of RSAES-OAEP and its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oaep<'a> {
    /// The hash of the label.
    pub hash: HashAlgorithm,
    /// The hash of the mask, MGF1, which is nearly always the same one.
    pub mask: HashAlgorithm,
    /// The label, empty when there is none.
    pub label: &'a [u8],
}

impl<'a> Oaep<'a> {
    /// The parameters with one hash for both uses.
    #[must_use]
    pub const fn new(hash: HashAlgorithm, label: &'a [u8]) -> Self {
        Self { hash, mask: hash, label }
    }

    /// EME-OAEP decoding (RFC 8017, 7.1.2, step 3). Its time tells only the length of the modulus, and that of the message
    /// when it is right: an answer that tells more is what Manger's attack needs.
    fn decode(&self, mut em: Vec<u8>) -> Result<Vec<u8>, RsaError> {
        let h_len = self.hash.output_len();
        let (first, rest) = em.split_at_mut(1);
        let (seed, db) = rest.split_at_mut(h_len);
        mgf1_xor(self.mask, db, seed);
        mgf1_xor(self.mask, seed, db);
        let (label, rest) = db.split_at(h_len);
        // All ones up to the first byte that is not zero.
        let mut is_padding = u64::MAX;
        let mut start = 0u64;
        let mut is_right = is_zero64(u64::from(first[0]));
        is_right &= is_zero64(u64::from(!ct_eq(label, self.hash.hash(self.label).as_ref())));
        for (&byte, place) in rest.iter().zip(1u64..) {
            let is_zero = is_zero64(u64::from(byte));
            let is_one = is_zero64(u64::from(byte ^ 1));
            is_right &= !is_padding | is_zero | is_one;
            start = select64(is_padding & is_one, place, start);
            is_padding &= is_zero;
        }
        is_right &= !is_padding;
        let message =
            usize::try_from(start).ok().and_then(|start| rest.get(start..)).ok_or(RsaError)?;
        let message = if is_right == 0 { Err(RsaError) } else { Ok(message.to_vec()) };
        em.fill(0);
        std::hint::black_box(&em);
        message
    }
}

impl RsaPublicKey {
    /// Encrypts `message` with RSAES-OAEP. `seed` is random and as long as the output of the hash.
    ///
    /// # Errors
    ///
    /// [`RsaError`] when the seed has another length or the message does not fit the modulus.
    pub fn encrypt_oaep(
        &self,
        oaep: &Oaep<'_>,
        seed: &[u8],
        message: &[u8],
    ) -> Result<Vec<u8>, RsaError> {
        let h_len = oaep.hash.output_len();
        let longest = self.bytes.checked_sub(2 * h_len + 2).ok_or(RsaError)?;
        if seed.len() != h_len || message.len() > longest {
            return Err(RsaError);
        }
        let mut em = vec![0u8; self.bytes];
        em[1..=h_len].copy_from_slice(seed);
        let start = self.bytes - message.len();
        em[start - 1] = 1;
        em[start..].copy_from_slice(message);
        let (masked_seed, db) = em[1..].split_at_mut(h_len);
        db[..h_len].copy_from_slice(oaep.hash.hash(oaep.label).as_ref());
        mgf1_xor(oaep.mask, masked_seed, db);
        mgf1_xor(oaep.mask, db, masked_seed);
        self.public_op(&em).ok_or(RsaError)
    }
}

impl RsaPrivateKey {
    /// Decrypts what [`RsaPublicKey::encrypt_oaep`] gave.
    ///
    /// # Errors
    ///
    /// [`RsaError`], always the same one, when the ciphertext is not of this key, hash and label.
    pub fn decrypt_oaep(&self, oaep: &Oaep<'_>, ciphertext: &[u8]) -> Result<Vec<u8>, RsaError> {
        let public = &self.public;
        if ciphertext.len() != public.bytes || public.bytes < 2 * oaep.hash.output_len() + 2 {
            return Err(RsaError);
        }
        let mut number = vec![0u64; public.mont.limbs()];
        bigint::from_be_bytes(ciphertext, &mut number);
        if ct_lt(&number, &public.mont.m) == 0 {
            return Err(RsaError);
        }
        oaep.decode(self.private_op(ciphertext)?)
    }
}
