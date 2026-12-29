//! HMAC, and the signatures of the keys of each kind.

use rt_crypto::curve25519::{Ed25519KeyPair, ed25519_verify};
use rt_crypto::ec::{EcPrivateKey, NamedCurve, ecdsa_verify};

use super::{Given, Kind, keys};
use crate::random::Pool;
use crate::{Error, Secret};

/// The padding of RSA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Padding {
    Pkcs1,
    Pss,
}

const PADDINGS: [Padding; 2] = [Padding::Pkcs1, Padding::Pss];
const NO_SIGNATURES: Error = Error::Input("a key that signs nothing");

pub(super) fn hmac(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    Ok(given.hash(0)?.hmac(given.part(0), given.part(1)).as_ref().to_vec())
}

pub(super) fn sign(given: &Given<'_>, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let (key, message) = (given.part(0), given.part(1));
    match given.kind(0)? {
        Kind::Rsa => rsa_sign(given, random),
        Kind::P256 => ecdsa_sign(NamedCurve::P256, given),
        Kind::P384 => ecdsa_sign(NamedCurve::P384, given),
        Kind::Ed25519 => Ok(Ed25519KeyPair::from_seed(keys::of_32(key)?).sign(message).to_vec()),
        Kind::X25519 => Err(NO_SIGNATURES),
    }
}

fn ecdsa_sign(curve: NamedCurve, given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let hash = given.hash(1)?;
    let key = EcPrivateKey::from_bytes(curve, given.part(0)).map_err(|_| keys::MALFORMED)?;
    Ok(key.sign_digest(hash, hash.hash(given.part(1)).as_ref()))
}

fn rsa_sign(given: &Given<'_>, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let (key, message, hash) = (keys::rsa_private(given.part(0))?, given.part(1), given.hash(1)?);
    let short = Error::Input("the key is too short for the hash and the salt");
    match given.choice(2, &PADDINGS)? {
        Padding::Pkcs1 => key.sign_pkcs1v15(hash, message).map_err(|_| short),
        Padding::Pss => {
            // A longer salt fits no key.
            let length = Some(given.number(3)).filter(|length| *length <= key.public_key().modulus_len());
            let salt = Secret::from(random.bytes(length.ok_or(short)?)?);
            key.sign_pss(hash, message, &salt).map_err(|_| short)
        }
    }
}

pub(super) fn verify(given: &Given<'_>) -> Result<bool, Error> {
    let (key, message, signature) = (given.part(0), given.part(1), given.part(2));
    let of_curve = |curve| Ok(ecdsa_verify(curve, key, given.hash(1)?, message, signature));
    match given.kind(0)? {
        Kind::Rsa => {
            let (key, hash) = (keys::rsa_public(key)?, given.hash(1)?);
            Ok(match given.choice(2, &PADDINGS)? {
                Padding::Pkcs1 => key.verify_pkcs1v15(hash, message, signature),
                Padding::Pss => {
                    let length = given.number(3);
                    length <= key.modulus_len() && key.verify_pss(hash, message, length, signature)
                }
            })
        }
        Kind::P256 => of_curve(NamedCurve::P256),
        Kind::P384 => of_curve(NamedCurve::P384),
        Kind::Ed25519 => Ok(ed25519_verify(key, message, signature)),
        Kind::X25519 => Err(NO_SIGNATURES),
    }
}
