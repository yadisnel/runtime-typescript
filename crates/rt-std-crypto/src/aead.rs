//! `aead`: encryption that detects changes.

use rt_crypto::aes::Aes;
use rt_crypto::chacha20poly1305::{ChaCha20Poly1305, extended};
use rt_crypto::modes::AesGcm;
use rt_std_encoding::{Base64, base64};

use crate::Error;
use crate::random::Pool;

/// The length of the tag at the end of every ciphertext.
pub const TAG_LEN: usize = 16;
/// The start of what [`seal`] writes.
const VERSION: &str = "v1.";
/// The length of a nonce of XChaCha20-Poly1305.
const LONG_NONCE: usize = 24;
/// The longest nonce of AES-GCM, as in OpenSSL.
const LONGEST_GCM_NONCE: usize = 128;

/// An algorithm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// AES-256-GCM.
    Aes256Gcm,
    /// AES-128-GCM.
    Aes128Gcm,
    /// ChaCha20-Poly1305 (RFC 8439).
    ChaCha20Poly1305,
    /// XChaCha20-Poly1305 (draft-irtf-cfrg-xchacha-03).
    XChaCha20Poly1305,
}

impl Algorithm {
    /// The length of a key.
    #[must_use]
    pub fn key_len(self) -> usize {
        if self == Algorithm::Aes128Gcm { 16 } else { 32 }
    }

    /// The length of a random nonce.
    #[must_use]
    pub fn nonce_len(self) -> usize {
        if self == Algorithm::XChaCha20Poly1305 { LONG_NONCE } else { 12 }
    }
}

/// A cipher with its key and the nonce of one message.
enum Cipher<'a> {
    Gcm(Box<AesGcm>, &'a [u8]),
    ChaCha(ChaCha20Poly1305, [u8; 12]),
}

impl<'a> Cipher<'a> {
    fn new(algorithm: Algorithm, key: &[u8], nonce: &'a [u8]) -> Result<Self, Error> {
        if key.len() != algorithm.key_len() {
            return Err(Error::Key("an AES-128 key has 16 bytes and the others 32"));
        }
        match algorithm {
            Algorithm::Aes128Gcm | Algorithm::Aes256Gcm => {
                if !(algorithm.nonce_len()..=LONGEST_GCM_NONCE).contains(&nonce.len()) {
                    return Err(Error::Input("a nonce of AES-GCM has from 12 to 128 bytes"));
                }
                let aes = Aes::new(key).map_err(|_| Error::Key("a key that AES does not take"))?;
                Ok(Cipher::Gcm(Box::new(AesGcm::new(aes)), nonce))
            }
            Algorithm::ChaCha20Poly1305 => {
                let nonce = nonce.try_into().map_err(|_| Error::Input("a nonce of ChaCha20-Poly1305 has 12 bytes"))?;
                Ok(Cipher::ChaCha(ChaCha20Poly1305::new(&array(key)), nonce))
            }
            Algorithm::XChaCha20Poly1305 => {
                let nonce = nonce.try_into().map_err(|_| Error::Input("a nonce of XChaCha20-Poly1305 has 24 bytes"))?;
                let (cipher, nonce) = extended(&array(key), nonce);
                Ok(Cipher::ChaCha(cipher, nonce))
            }
        }
    }
}

/// The key as an array. Its length is that of the algorithm.
fn array(key: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(key);
    out
}

/// Encrypts `plaintext` and adds the tag, which also covers `aad`. The same key and nonce never go with two messages:
/// [`Pool::bytes`] with [`Algorithm::nonce_len`] gives a new nonce.
///
/// # Errors
///
/// [`Error::Key`] and [`Error::Input`] for a key or a nonce of another length.
pub fn encrypt(algorithm: Algorithm, key: &[u8], nonce: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
    Ok(match Cipher::new(algorithm, key, nonce)? {
        Cipher::Gcm(cipher, nonce) => cipher.seal(nonce, aad, plaintext),
        Cipher::ChaCha(cipher, nonce) => cipher.seal(&nonce, aad, plaintext),
    })
}

/// Checks the tag of `ciphertext` and decrypts it.
///
/// # Errors
///
/// [`Error::Auth`] when the tag does not match, and those of [`encrypt`].
pub fn decrypt(
    algorithm: Algorithm,
    key: &[u8],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, Error> {
    match Cipher::new(algorithm, key, nonce)? {
        Cipher::Gcm(cipher, nonce) => cipher.open(nonce, aad, ciphertext),
        Cipher::ChaCha(cipher, nonce) => cipher.open(&nonce, aad, ciphertext),
    }
    .map_err(|_| Error::Auth)
}

/// Encrypts `plaintext` with XChaCha20-Poly1305 and a random nonce, as `v1.` and the base64url of the nonce and the
/// ciphertext, for tokens and cookies.
///
/// # Errors
///
/// [`Error::Key`] for a key that does not have 32 bytes, and [`Error::Random`].
pub fn seal(key: &[u8], plaintext: &[u8], aad: &[u8], random: &mut Pool) -> Result<String, Error> {
    let nonce = random.bytes(LONG_NONCE)?;
    let ciphertext = encrypt(Algorithm::XChaCha20Poly1305, key, &nonce, plaintext, aad)?;
    let text = base64::encode(&[nonce, ciphertext].concat(), true, false);
    Ok(text.into_iter().fold(VERSION.to_owned(), |mut sealed, byte| {
        sealed.push(byte.into());
        sealed
    }))
}

/// The plaintext of what [`seal`] wrote.
///
/// # Errors
///
/// [`Error::Auth`] for any other text, and [`Error::Key`] for a key that does not have 32 bytes.
pub fn open(key: &[u8], sealed: &str, aad: &[u8]) -> Result<Vec<u8>, Error> {
    // One text for each message: neither padding nor bits that say nothing.
    let text = sealed.strip_prefix(VERSION).filter(|text| !text.contains('='));
    let bytes = text.and_then(|text| base64::decode(text.as_bytes(), Base64 { url: true, strict: true }).ok());
    let bytes = bytes.unwrap_or_default();
    let (nonce, ciphertext) = bytes.split_at_checked(LONG_NONCE).unwrap_or((&[0; LONG_NONCE], &[]));
    decrypt(Algorithm::XChaCha20Poly1305, key, nonce, ciphertext, aad)
}
