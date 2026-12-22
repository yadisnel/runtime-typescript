//! `hash`: SHA-2 and BLAKE3.

use rt_blake3::{Hasher as Blake3, KEY_LEN};
use rt_crypto::sha512::{Sha384, Sha512};
use rt_crypto::{Digest, Sha256};

use crate::Error;

/// The longest BLAKE3 output that [`blake3`] gives, 1 MiB.
pub const MAX_BLAKE3_LEN: usize = 1 << 20;

/// A hash function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// SHA-256.
    Sha256,
    /// SHA-384.
    Sha384,
    /// SHA-512.
    Sha512,
    /// BLAKE3, with 32 bytes of output.
    Blake3,
}

/// The hash of `data`.
#[must_use]
pub fn hash(algorithm: Algorithm, data: &[u8]) -> Vec<u8> {
    let mut hasher = Hasher::new(algorithm);
    hasher.update(data);
    hasher.digest()
}

/// `length` bytes of the BLAKE3 hash of `data`, with a key of 32 bytes when there is one.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length, and [`Error::Input`] for a length of 0 or over [`MAX_BLAKE3_LEN`].
pub fn blake3(data: &[u8], key: Option<&[u8]>, length: usize) -> Result<Vec<u8>, Error> {
    let mut hasher = match key.map(<[u8; KEY_LEN]>::try_from) {
        None => Blake3::new(),
        Some(Ok(key)) => Blake3::new_keyed(&key),
        Some(Err(_)) => return Err(Error::Key("a BLAKE3 key has 32 bytes")),
    };
    if length == 0 || length > MAX_BLAKE3_LEN {
        return Err(Error::Input("the length of a BLAKE3 hash is from 1 to 1048576"));
    }
    hasher.update(data);
    let mut out = vec![0; length];
    hasher.finalize(&mut out);
    Ok(out)
}

#[derive(Clone)]
enum State {
    Sha256(Sha256),
    Sha384(Sha384),
    Sha512(Sha512),
    Blake3(Box<Blake3>),
}

/// A hash of data that comes in pieces.
#[derive(Clone)]
pub struct Hasher(State);

impl Hasher {
    /// The hash of no data.
    #[must_use]
    pub fn new(algorithm: Algorithm) -> Self {
        Self(match algorithm {
            Algorithm::Sha256 => State::Sha256(Digest::new()),
            Algorithm::Sha384 => State::Sha384(Digest::new()),
            Algorithm::Sha512 => State::Sha512(Digest::new()),
            Algorithm::Blake3 => State::Blake3(Box::default()),
        })
    }

    /// Adds `data`.
    pub fn update(&mut self, data: &[u8]) {
        match &mut self.0 {
            State::Sha256(state) => Digest::update(state, data),
            State::Sha384(state) => Digest::update(state, data),
            State::Sha512(state) => Digest::update(state, data),
            State::Blake3(state) => state.update(data),
        }
    }

    /// The hash of the data so far. More data can come after it.
    #[must_use]
    pub fn digest(&self) -> Vec<u8> {
        match self.0.clone() {
            State::Sha256(state) => state.finish().as_ref().to_vec(),
            State::Sha384(state) => state.finish().as_ref().to_vec(),
            State::Sha512(state) => state.finish().as_ref().to_vec(),
            State::Blake3(state) => {
                let mut out = vec![0; rt_blake3::OUT_LEN];
                state.finalize(&mut out);
                out
            }
        }
    }
}
