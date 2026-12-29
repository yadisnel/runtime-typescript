//! `hmac`: message authentication with SHA-2 (RFC 2104).

use rt_crypto::HashAlgorithm;

use crate::constant_time_equal;

/// The hash function of an HMAC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// HMAC-SHA-256.
    Sha256,
    /// HMAC-SHA-384.
    Sha384,
    /// HMAC-SHA-512.
    Sha512,
}

/// The HMAC of `data`.
#[must_use]
pub fn sign(algorithm: Algorithm, key: &[u8], data: &[u8]) -> Vec<u8> {
    let hash = match algorithm {
        Algorithm::Sha256 => HashAlgorithm::Sha256,
        Algorithm::Sha384 => HashAlgorithm::Sha384,
        Algorithm::Sha512 => HashAlgorithm::Sha512,
    };
    hash.hmac(key, data).as_ref().to_vec()
}

/// Whether `mac` is the whole HMAC of `data`, compared in constant time.
#[must_use]
pub fn verify(algorithm: Algorithm, key: &[u8], data: &[u8], mac: &[u8]) -> bool {
    constant_time_equal(&sign(algorithm, key, data), mac)
}

/// The HMAC-SHA1 of `data`, for the codes of authenticator apps (RFC 6238). `rt:crypto` does not have it.
#[must_use]
pub fn sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    HashAlgorithm::Sha1.hmac(key, data).as_ref().to_vec()
}
