//! `kdf`: keys from other keys and from passwords.

use rt_argon2::{Input, argon2id as argon2};
use rt_crypto::pbkdf2::pbkdf2 as derive;
use rt_crypto::sha512::Sha512;
use rt_crypto::{Digest, Sha256, hkdf as expansion};

use crate::{Error, Secret};

pub use rt_argon2::Params;
pub use rt_scrypt::Params as ScryptParams;

/// The shortest salt of Argon2id (RFC 9106, section 3.1).
const LEAST_SALT: usize = 8;
/// The longest key from a password, 1 MiB.
const LONGEST_KEY: usize = 1 << 20;

/// The hash function of HKDF and PBKDF2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hash {
    /// SHA-256.
    Sha256,
    /// SHA-512.
    Sha512,
}

/// HKDF (RFC 5869): `length` bytes from the key `ikm`, different for each `info`.
///
/// # Errors
///
/// [`Error::Input`] for a length of 0 or over 255 hashes.
pub fn hkdf(hash: Hash, ikm: &[u8], salt: &[u8], info: &[u8], length: usize) -> Result<Secret, Error> {
    fn run<D: Digest>(ikm: &[u8], salt: &[u8], info: &[u8], out: &mut [u8]) -> bool {
        expansion::expand::<D>(expansion::extract::<D>(salt, ikm).as_ref(), info, out).is_ok()
    }
    const RANGE: Error = Error::Input("the length of an HKDF key is from 1 byte to 255 hashes");
    if length == 0 || length > 255 * Sha512::OUTPUT_LEN {
        return Err(RANGE);
    }
    let mut out = vec![0; length];
    let fits = match hash {
        Hash::Sha256 => run::<Sha256>(ikm, salt, info, &mut out),
        Hash::Sha512 => run::<Sha512>(ikm, salt, info, &mut out),
    };
    if fits { Ok(out.into()) } else { Err(RANGE) }
}

fn password_key(length: usize) -> Result<Vec<u8>, Error> {
    if length == 0 || length > LONGEST_KEY {
        return Err(Error::Input("the length of a key from a password is from 1 to 1048576 bytes"));
    }
    Ok(vec![0; length])
}

/// PBKDF2 (RFC 8018): `length` bytes from `password`. It is slow.
///
/// # Errors
///
/// [`Error::Input`] without iterations, and for a length of 0 or over 1 MiB.
pub fn pbkdf2(hash: Hash, password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Result<Secret, Error> {
    if iterations == 0 {
        return Err(Error::Input("PBKDF2 has at least one iteration"));
    }
    let mut out = password_key(length)?;
    match hash {
        Hash::Sha256 => derive::<Sha256>(password, salt, iterations, &mut out),
        Hash::Sha512 => derive::<Sha512>(password, salt, iterations, &mut out),
    }
    Ok(out.into())
}

/// Argon2id (RFC 9106): `length` bytes from `password`. It is slow and uses `params.memory_kib` of memory, at most
/// `limit_kib`, which is what the core can give.
///
/// # Errors
///
/// [`Error::Input`] for parameters outside RFC 9106 or over the limit, a salt under 8 bytes, and a length under 4 bytes
/// or over 1 MiB.
pub fn argon2id(password: &[u8], salt: &[u8], params: Params, length: usize, limit_kib: u32) -> Result<Secret, Error> {
    if salt.len() < LEAST_SALT {
        return Err(Error::Input("the salt of Argon2id has at least 8 bytes"));
    }
    if params.memory_kib > limit_kib {
        return Err(Error::Input("Argon2id asks for more memory than the core has"));
    }
    let mut out = password_key(length)?;
    let input = Input { password, salt, ..Input::default() };
    argon2(&input, params, &mut out).map_err(|error| {
        Error::Input(match error {
            rt_argon2::Error::OutputLength => "the output of Argon2id has at least 4 bytes",
            rt_argon2::Error::Memory => "Argon2id needs 8 KiB of memory for each lane",
            rt_argon2::Error::Iterations => "Argon2id has at least one iteration",
            rt_argon2::Error::Parallelism => "Argon2id has from 1 to 16777215 lanes",
            rt_argon2::Error::InputLength | rt_argon2::Error::OutOfMemory => "Argon2id does not fit in memory",
        })
    })?;
    Ok(out.into())
}

/// The bcrypt hash of `password`, of 23 bytes, to check one that another system stored. It is slow.
///
/// # Errors
///
/// [`Error::Input`] for a salt that has not 16 bytes, and for a cost out of 4 to 31.
pub fn bcrypt(password: &[u8], salt: &[u8], cost: u32) -> Result<Secret, Error> {
    let salt = salt.try_into().map_err(|_| Error::Input("the salt of bcrypt has 16 bytes"))?;
    let hash = rt_bcrypt::bcrypt(cost, salt, password).ok_or(Error::Input("the cost of bcrypt is from 4 to 31"))?;
    Ok(hash.to_vec().into())
}

/// scrypt (RFC 7914): `length` bytes from `password`, to check one that another system stored. It is slow and uses at most
/// `limit` KiB of memory.
///
/// # Errors
///
/// [`Error::Input`] for parameters outside RFC 7914 or over the limit, and for a length of 0 or over 1 MiB.
pub fn scrypt(password: &[u8], salt: &[u8], params: ScryptParams, length: usize, limit: u32) -> Result<Secret, Error> {
    let memory = params.memory_kib().ok_or(Error::Input("parameters that scrypt does not take"))?;
    if memory > u64::from(limit) {
        return Err(Error::Input("scrypt asks for more memory than the core has"));
    }
    let mut out = password_key(length)?;
    if rt_scrypt::scrypt(password, salt, params, &mut out) {
        Ok(out.into())
    } else {
        Err(Error::Input("parameters that scrypt does not take"))
    }
}
