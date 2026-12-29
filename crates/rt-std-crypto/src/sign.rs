//! `sign`: signatures with Ed25519, ECDSA and RSA.

use rt_crypto::HashAlgorithm;
use rt_crypto::curve25519::{Ed25519KeyPair, ed25519_verify as verify_ed25519};
use rt_crypto::rsa::RsaPrivateKey;
use rt_x509::pem::{self, label};
use rt_x509::{PrivateKey, PublicKey, SignatureAlgorithm};

use crate::keys::Curve;
use crate::random::Pool;
use crate::{Error, Secret};

/// The shortest modulus of RSA, in bits.
pub const LEAST_RSA_BITS: usize = 2048;
/// The length of the salt of RSASSA-PSS, that of the hash.
const SALT_LEN: usize = 32;

const ED25519_LENGTH: Error = Error::Key("an Ed25519 key has 32 bytes");
const PRIVATE: Error = Error::Key("not a private key in PEM without a password");
const PUBLIC: Error = Error::Key("not a public key in PEM");
const OTHER_CURVE: Error = Error::Key("a key of another algorithm or curve");
const NOT_RSA: Error = Error::Key("not an RSA key of at least 2048 bits for this scheme");

/// A pair of keys of 32 bytes.
#[derive(Clone, Debug)]
pub struct KeyPair {
    /// The public key.
    pub public: [u8; 32],
    /// The secret key.
    pub secret: Secret,
}

/// A new pair of keys of Ed25519. The secret one is the seed of RFC 8032.
///
/// # Errors
///
/// [`Error::Random`].
pub fn ed25519_generate(random: &mut Pool) -> Result<KeyPair, Error> {
    let secret = random.array::<32>()?;
    Ok(KeyPair { public: Ed25519KeyPair::from_seed(&secret).public_key(), secret: secret.to_vec().into() })
}

/// The public key of the secret one `secret`.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length.
pub fn ed25519_public(secret: &[u8]) -> Result<[u8; 32], Error> {
    let seed = secret.try_into().map_err(|_| ED25519_LENGTH)?;
    Ok(Ed25519KeyPair::from_seed(seed).public_key())
}

/// Signs `message` with Ed25519.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length.
pub fn ed25519_sign(secret: &[u8], message: &[u8]) -> Result<[u8; 64], Error> {
    let seed = secret.try_into().map_err(|_| ED25519_LENGTH)?;
    Ok(Ed25519KeyPair::from_seed(seed).sign(message))
}

/// Whether `signature` is one of `message` with Ed25519.
///
/// # Errors
///
/// [`Error::Key`] for a key of another length.
pub fn ed25519_verify(public: &[u8], message: &[u8], signature: &[u8]) -> Result<bool, Error> {
    if public.len() != 32 {
        return Err(ED25519_LENGTH);
    }
    Ok(verify_ed25519(public, message, signature))
}

fn private_key(pem: &str) -> Result<PrivateKey, Error> {
    PrivateKey::from_pem(pem, None).map_err(|_| PRIVATE)
}

fn public_key(text: &str) -> Result<PublicKey, Error> {
    let blocks = pem::parse_label(text, label::PUBLIC_KEY).map_err(|_| PUBLIC)?;
    blocks.first().and_then(|der| PublicKey::from_spki(der).ok()).ok_or(PUBLIC)
}

/// Signs `message` with ECDSA and the hash of the curve. The signature is DER, and the same for the same message
/// (RFC 6979).
///
/// # Errors
///
/// [`Error::Key`] for a text that is not a private key of `curve`.
pub fn ecdsa_sign(curve: Curve, private_pem: &str, message: &[u8]) -> Result<Vec<u8>, Error> {
    match private_key(private_pem)? {
        PrivateKey::Ec(key) if key.curve() == curve.named() => Ok(rt_crypto::ec::ecdsa_sig_to_der(&key.sign(message))),
        _ => Err(OTHER_CURVE),
    }
}

/// Whether `signature` is one of `message` with ECDSA and the hash of the curve.
///
/// # Errors
///
/// [`Error::Key`] for a text that is not a public key of `curve`.
pub fn ecdsa_verify(curve: Curve, public_pem: &str, message: &[u8], signature: &[u8]) -> Result<bool, Error> {
    let key = public_key(public_pem)?;
    match &key {
        PublicKey::Ec { curve: other, .. } if *other == curve.named() => {
            Ok(key.verify(SignatureAlgorithm::Ecdsa(curve.named().hash()), message, signature).is_ok())
        }
        _ => Err(OTHER_CURVE),
    }
}

/// How RSA signs, always with SHA-256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RsaScheme {
    /// RSASSA-PKCS1-v1_5.
    Pkcs1Sha256,
    /// RSASSA-PSS with a salt of 32 bytes.
    PssSha256,
}

/// Signs `message` with RSA.
///
/// # Errors
///
/// [`Error::Key`] for a text that is not a private key of RSA of [`LEAST_RSA_BITS`], and [`Error::Random`] for the salt.
pub fn rsa_sign(scheme: RsaScheme, private_pem: &str, message: &[u8], random: &mut Pool) -> Result<Vec<u8>, Error> {
    let key = private_key(private_pem)?;
    let PrivateKey::Rsa(key, _) = &key else { return Err(NOT_RSA) };
    if key.public_key().modulus_bits() < LEAST_RSA_BITS {
        return Err(NOT_RSA);
    }
    sign_with(scheme, key, message, random)
}

fn sign_with(scheme: RsaScheme, key: &RsaPrivateKey, message: &[u8], random: &mut Pool) -> Result<Vec<u8>, Error> {
    let hash = HashAlgorithm::Sha256;
    match scheme {
        RsaScheme::Pkcs1Sha256 => key.sign_pkcs1v15(hash, message),
        RsaScheme::PssSha256 => key.sign_pss(hash, message, &random.array::<SALT_LEN>()?),
    }
    // The key checks its own signature, and fails when its numbers do not belong together.
    .map_err(|_| Error::Key("the numbers of the RSA key do not belong together"))
}

/// Whether `signature` is one of `message` with RSA.
///
/// # Errors
///
/// [`Error::Key`] for a text that is not a public key of RSA of [`LEAST_RSA_BITS`] that takes `scheme`.
pub fn rsa_verify(scheme: RsaScheme, public_pem: &str, message: &[u8], signature: &[u8]) -> Result<bool, Error> {
    let key = public_key(public_pem)?;
    let algorithm = match scheme {
        RsaScheme::Pkcs1Sha256 => SignatureAlgorithm::RsaPkcs1(HashAlgorithm::Sha256),
        RsaScheme::PssSha256 => SignatureAlgorithm::RsaPss { hash: HashAlgorithm::Sha256, salt_len: SALT_LEN },
    };
    let (PublicKey::Rsa(numbers) | PublicKey::RsaPss { key: numbers, .. }) = &key else { return Err(NOT_RSA) };
    if numbers.modulus_bits() < LEAST_RSA_BITS {
        return Err(NOT_RSA);
    }
    match key.verify(algorithm, message, signature) {
        Ok(()) => Ok(true),
        Err(rt_x509::Error::BadSignature) => Ok(false),
        Err(_) => Err(NOT_RSA),
    }
}
