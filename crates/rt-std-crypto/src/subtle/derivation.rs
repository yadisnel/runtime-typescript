//! HKDF, PBKDF2 and the shared secrets of two keys.

use rt_crypto::curve25519::x25519_agree;
use rt_crypto::ec::{EcPrivateKey, NamedCurve};
use rt_crypto::sha512::{Sha384, Sha512};
use rt_crypto::{HashAlgorithm, Sha1, Sha256, hkdf as of_hkdf, pbkdf2 as of_pbkdf2};

use super::{Given, Kind, keys};
use crate::Error;

/// The most bytes that a program derives at once, 64 MiB.
const LONGEST: usize = 64 << 20;
const TOO_MANY: Error = Error::Input("more bytes than the derivation gives");

/// Room for the bytes that the number `at` asks for.
fn room(given: &Given<'_>, at: usize) -> Result<Vec<u8>, Error> {
    let length = Some(given.number(at)).filter(|length| *length <= LONGEST);
    length.map(|length| vec![0; length]).ok_or(TOO_MANY)
}

pub(super) fn hkdf(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (key, salt, info) = (given.part(0), given.part(1), given.part(2));
    let mut out = room(given, 1)?;
    let hash = given.hash(0)?;
    let secret = hash.hmac(salt, key);
    let expanded = match hash {
        HashAlgorithm::Sha1 => of_hkdf::expand::<Sha1>(secret.as_ref(), info, &mut out),
        HashAlgorithm::Sha384 => of_hkdf::expand::<Sha384>(secret.as_ref(), info, &mut out),
        HashAlgorithm::Sha512 => of_hkdf::expand::<Sha512>(secret.as_ref(), info, &mut out),
        _ => of_hkdf::expand::<Sha256>(secret.as_ref(), info, &mut out),
    };
    expanded.map(|()| out).map_err(|_| TOO_MANY)
}

pub(super) fn pbkdf2(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (password, salt) = (given.part(0), given.part(1));
    let iterations = u32::try_from(given.number(1)).ok().filter(|count| *count > 0);
    let iterations = iterations.ok_or(Error::Input("PBKDF2 has one iteration at least"))?;
    let mut out = room(given, 2)?;
    match given.hash(0)? {
        HashAlgorithm::Sha1 => of_pbkdf2::pbkdf2::<Sha1>(password, salt, iterations, &mut out),
        HashAlgorithm::Sha384 => of_pbkdf2::pbkdf2::<Sha384>(password, salt, iterations, &mut out),
        HashAlgorithm::Sha512 => of_pbkdf2::pbkdf2::<Sha512>(password, salt, iterations, &mut out),
        _ => of_pbkdf2::pbkdf2::<Sha256>(password, salt, iterations, &mut out),
    }
    Ok(out)
}

pub(super) fn agree(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (key, peer) = (given.part(0), given.part(1));
    let of_curve = |curve| {
        let key = EcPrivateKey::from_bytes(curve, key).map_err(|_| keys::MALFORMED)?;
        key.agree(peer).map_err(|_| keys::MALFORMED)
    };
    match given.kind(0)? {
        Kind::P256 => of_curve(NamedCurve::P256),
        Kind::P384 => of_curve(NamedCurve::P384),
        Kind::X25519 => {
            let weak = Error::Input("the public key of the other side gives the same secret to all");
            x25519_agree(keys::of_32(key)?, keys::of_32(peer)?).map(Vec::from).map_err(|_| weak)
        }
        Kind::Rsa | Kind::Ed25519 => Err(Error::Input("a key that agrees with no other")),
    }
}
