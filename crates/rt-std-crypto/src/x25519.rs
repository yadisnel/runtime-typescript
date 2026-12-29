//! `x25519`: a shared secret from two pairs of keys (RFC 7748).

use rt_crypto::curve25519::{x25519_agree, x25519_base};

use crate::random::Pool;
use crate::sign::KeyPair;
use crate::{Error, Secret};

const LENGTH: Error = Error::Key("an X25519 key has 32 bytes");

/// A new pair of keys.
///
/// # Errors
///
/// [`Error::Random`].
pub fn generate(random: &mut Pool) -> Result<KeyPair, Error> {
    let secret = random.array::<32>()?;
    Ok(KeyPair { public: x25519_base(&secret), secret: secret.to_vec().into() })
}

/// The public key of the secret one `secret`.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length.
pub fn public(secret: &[u8]) -> Result<[u8; 32], Error> {
    Ok(x25519_base(secret.try_into().map_err(|_| LENGTH)?))
}

/// The secret that `secret` shares with the owner of `peer`. It goes through [`crate::kdf::hkdf`] before it is a key.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length, and for a public key that gives zero with every secret one.
pub fn agree(secret: &[u8], peer: &[u8]) -> Result<Secret, Error> {
    let (secret, peer) = (secret.try_into().map_err(|_| LENGTH)?, peer.try_into().map_err(|_| LENGTH)?);
    let shared = x25519_agree(secret, peer).map_err(|_| Error::Key("the public key has a small order"))?;
    Ok(shared.to_vec().into())
}
