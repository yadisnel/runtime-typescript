//! The formats of a key: `raw`, `spki`, `pkcs8` and the numbers of a JSON Web Key.

use rt_crypto::curve25519::{Ed25519KeyPair, x25519_base};
use rt_crypto::ec::{EcPrivateKey, NamedCurve};
use rt_crypto::rsa::{GenerateError, KeySize, RsaPrivateKey, RsaPublicKey};
use rt_x509::der::{self, Reader, tag};
use rt_x509::{PrivateKey, PublicKey};

use super::{Given, Kind, fields};
use crate::random::Pool;
use crate::{Error, Secret};

pub(super) const MALFORMED: Error = Error::Key("the key is malformed, or of another algorithm");
/// The object identifier of X25519 (RFC 8410).
const X25519: [u8; 3] = [0x2b, 0x65, 0x6e];
/// The random bytes that choose a key of P-384, 8 more than the key: a longer number has less bias.
const RANDOM_LEN: usize = 56;
/// How many numbers a private key of RSA has, after its version.
const RSA_NUMBERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Raw,
    Spki,
    Pkcs8,
}

const FORMATS: [Format; 3] = [Format::Raw, Format::Spki, Format::Pkcs8];

/// The 32 bytes of a key of Curve25519.
pub(super) fn of_32(bytes: &[u8]) -> Result<&[u8; 32], Error> {
    bytes.try_into().map_err(|_| MALFORMED)
}

/// The public key of RSA whose material is `material`.
pub(super) fn rsa_public(material: &[u8]) -> Result<RsaPublicKey, Error> {
    let numbers = numbers(material)?;
    let [n, e] = numbers[..] else { return Err(MALFORMED) };
    RsaPublicKey::new(n, e).map_err(|_| MALFORMED)
}

/// The private key of RSA whose material is `material`.
pub(super) fn rsa_private(material: &[u8]) -> Result<RsaPrivateKey, Error> {
    match PrivateKey::from_pkcs1(material) {
        Ok(PrivateKey::Rsa(key, _)) => Ok(key),
        _ => Err(MALFORMED),
    }
}

/// The numbers of a sequence of them.
fn numbers(sequence: &[u8]) -> Result<Vec<&[u8]>, Error> {
    let read = || {
        let mut reader = Reader::new(der::read_single(sequence, tag::SEQUENCE)?.value);
        let mut numbers = Vec::new();
        while !reader.is_empty() {
            numbers.push(der::unsigned(reader.read(tag::INTEGER)?)?);
        }
        Ok::<_, rt_x509::Error>(numbers)
    };
    read().map_err(|_| MALFORMED)
}

fn curve(kind: Kind) -> Option<NamedCurve> {
    match kind {
        Kind::P256 => Some(NamedCurve::P256),
        Kind::P384 => Some(NamedCurve::P384),
        Kind::Rsa | Kind::Ed25519 | Kind::X25519 => None,
    }
}

/// Checks that `bytes` is a point of `curve`, not compressed.
fn check_point(curve: NamedCurve, bytes: &[u8]) -> Result<(), Error> {
    let length = curve.scalar_len();
    if bytes.len() != 1 + 2 * length || bytes[0] != 4 {
        return Err(MALFORMED);
    }
    // The agreement with the key 1 reads the point.
    let mut one = vec![0; length];
    one[length - 1] = 1;
    EcPrivateKey::from_bytes(curve, &one).and_then(|one| one.agree(bytes)).map(drop).map_err(|_| MALFORMED)
}

/// The material of the public key of `private`.
fn public_of(kind: Kind, private: &[u8]) -> Result<Vec<u8>, Error> {
    if let Some(curve) = curve(kind) {
        return Ok(EcPrivateKey::from_bytes(curve, private).map_err(|_| MALFORMED)?.public_key());
    }
    Ok(match kind {
        Kind::Ed25519 => Ed25519KeyPair::from_seed(of_32(private)?).public_key().to_vec(),
        Kind::X25519 => x25519_base(of_32(private)?).to_vec(),
        _ => PublicKey::Rsa(rsa_private(private)?.public_key().clone()).key_bytes(),
    })
}

/// The algorithm of a key of X25519, which has no parameters.
fn x25519_algorithm() -> Vec<u8> {
    der::sequence(&[&der::object_id(&X25519)])
}

/// The contents of `data`, an `spki` of X25519.
fn x25519_spki(data: &[u8]) -> Result<Vec<u8>, rt_x509::Error> {
    let mut reader = Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    let algorithm = reader.read_tlv(tag::SEQUENCE)?.raw;
    let key = der::octet_aligned_bits(reader.read(tag::BIT_STRING)?)?;
    reader.finish()?;
    if algorithm == x25519_algorithm() { Ok(key.to_vec()) } else { Err(rt_x509::Error::UnsupportedAlgorithm) }
}

/// The algorithm of `data`, a `pkcs8`, and its key.
fn pkcs8(data: &[u8]) -> Result<(&[u8], &[u8]), rt_x509::Error> {
    let mut reader = Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    if der::small_unsigned(reader.read(tag::INTEGER)?)? > 1 {
        return Err(rt_x509::Error::Der);
    }
    let algorithm = reader.read_tlv(tag::SEQUENCE)?.raw;
    let key = reader.read(tag::OCTET_STRING)?;
    reader.read_optional(tag::context(0))?;
    reader.read_optional(tag::context_primitive(1))?;
    reader.finish()?;
    Ok((algorithm, key))
}

/// The material of the private key `data`, a `pkcs8`, when it is of `kind`.
fn of_private(kind: Kind, data: &[u8]) -> Result<Vec<u8>, Error> {
    let (algorithm, inside) = pkcs8(data).map_err(|_| MALFORMED)?;
    let octets = || der::read_single(inside, tag::OCTET_STRING).map(|octets| octets.value.to_vec());
    if kind == Kind::X25519 {
        return octets().ok().filter(|_| algorithm == x25519_algorithm()).ok_or(MALFORMED);
    }
    match PrivateKey::from_pkcs8(data).map_err(|_| MALFORMED)? {
        PrivateKey::Rsa(..) if kind == Kind::Rsa => Ok(inside.to_vec()),
        PrivateKey::Ec(key) if curve(kind) == Some(key.curve()) => Ok(key.to_bytes()),
        PrivateKey::Ed25519(..) if kind == Kind::Ed25519 => octets().map_err(|_| MALFORMED),
        _ => Err(MALFORMED),
    }
}

/// The material of the public key `data`, an `spki`, when it is of `kind`.
fn of_public(kind: Kind, data: &[u8]) -> Result<Vec<u8>, Error> {
    if kind == Kind::X25519 {
        return x25519_spki(data).map_err(|_| MALFORMED);
    }
    let key = PublicKey::from_spki(data).map_err(|_| MALFORMED)?;
    let is_right = match &key {
        PublicKey::Rsa(_) => kind == Kind::Rsa,
        PublicKey::Ec { curve: found, .. } => curve(kind) == Some(*found),
        PublicKey::Ed25519(_) => kind == Kind::Ed25519,
        PublicKey::RsaPss { .. } => false,
    };
    is_right.then(|| key.key_bytes()).ok_or(MALFORMED)
}

pub(super) fn import(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (data, kind) = (given.part(0), given.kind(1)?);
    let material = match given.choice(0, &FORMATS)? {
        Format::Raw => data.to_vec(),
        Format::Spki => of_public(kind, data)?,
        Format::Pkcs8 => {
            let material = of_private(kind, data)?;
            if matches!(kind, Kind::Ed25519 | Kind::X25519) {
                of_32(&material)?;
            }
            return Ok(material);
        }
    };
    match (kind, curve(kind)) {
        (_, Some(curve)) => check_point(curve, &material)?,
        (Kind::Rsa, _) => drop(rsa_public(&material)?),
        _ => drop(of_32(&material)?),
    }
    Ok(material)
}

pub(super) fn export(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (material, kind) = (given.part(0), given.kind(1)?);
    match given.choice(0, &FORMATS)? {
        Format::Raw => Ok(material.to_vec()),
        Format::Spki => export_public(kind, material),
        Format::Pkcs8 => export_private(kind, material),
    }
}

fn export_public(kind: Kind, material: &[u8]) -> Result<Vec<u8>, Error> {
    if let Some(curve) = curve(kind) {
        return Ok(PublicKey::Ec { curve, point: material.to_vec() }.to_spki());
    }
    Ok(match kind {
        Kind::Ed25519 => PublicKey::Ed25519(*of_32(material)?).to_spki(),
        Kind::X25519 => der::sequence(&[&x25519_algorithm(), &der::bits(material)]),
        _ => PublicKey::Rsa(rsa_public(material)?).to_spki(),
    })
}

fn export_private(kind: Kind, material: &[u8]) -> Result<Vec<u8>, Error> {
    if let Some(curve) = curve(kind) {
        let key = EcPrivateKey::from_bytes(curve, material).map_err(|_| MALFORMED)?;
        return Ok(PrivateKey::Ec(key).to_pkcs8());
    }
    Ok(match kind {
        Kind::Ed25519 => PrivateKey::ed25519(of_32(material)?).to_pkcs8(),
        Kind::X25519 => {
            let key = Secret::from(der::octets(material));
            der::sequence(&[&der::small_integer(0), &x25519_algorithm(), &der::octets(&key)])
        }
        _ => PrivateKey::from_pkcs1(material).map_err(|_| MALFORMED)?.to_pkcs8(),
    })
}

/// The numbers of a JSON Web Key, in this order: `n`, `e`, `d`, `p`, `q`, `dp`, `dq` and `qi` of RSA; `x`, `y` and `d` of
/// a curve; and `x` and `d` of Curve25519. A public key has no `d` nor what follows.
pub(super) fn import_fields(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (kind, is_private) = (given.kind(0)?, given.number(1) == 1);
    if kind == Kind::Rsa {
        return rsa_import(given.parts, is_private);
    }
    let (public, private) = match curve(kind) {
        Some(curve) => {
            let (x, y) = (given.part(0), given.part(1));
            // The two of the same length, so that a byte of one is not of the other.
            if x.len() != y.len() {
                return Err(MALFORMED);
            }
            let point = [&[4], x, y].concat();
            check_point(curve, &point)?;
            (point, given.part(2))
        }
        None => (of_32(given.part(0))?.to_vec(), given.part(1)),
    };
    if !is_private {
        return Ok(public);
    }
    let length = curve(kind).map_or(32, NamedCurve::scalar_len);
    let is_pair = private.len() == length && public_of(kind, private)? == public;
    is_pair.then(|| private.to_vec()).ok_or(MALFORMED)
}

fn rsa_import(numbers: &[&[u8]], is_private: bool) -> Result<Vec<u8>, Error> {
    let count = if is_private { RSA_NUMBERS } else { 2 };
    // A number has no zeros at its start (RFC 7518, 6.3.1.1).
    if numbers.len() != count || numbers.iter().any(|number| number.first().is_none_or(|first| *first == 0)) {
        return Err(MALFORMED);
    }
    let written: Vec<Secret> = numbers.iter().map(|number| der::unsigned_integer(number).into()).collect();
    let version = der::small_integer(0);
    let parts = is_private.then_some(&version[..]).into_iter().chain(written.iter().map(|number| &**number));
    let material = der::sequence(&parts.collect::<Vec<_>>());
    if is_private {
        rsa_private(&material)?;
    } else {
        rsa_public(&material)?;
    }
    Ok(material)
}

pub(super) fn export_fields(given: &Given<'_>) -> Result<Vec<u8>, Error> {
    let (material, kind, is_private) = (given.part(0), given.kind(0)?, given.number(1) == 1);
    if kind == Kind::Rsa {
        let all = numbers(material)?;
        // Those of a private key come after its version.
        return fields(all.get(usize::from(is_private)..).unwrap_or_default());
    }
    let public = if is_private { public_of(kind, material)? } else { material.to_vec() };
    let secret = is_private.then_some(material);
    let public: Vec<&[u8]> = match curve(kind) {
        Some(curve) => public.get(1..).ok_or(MALFORMED)?.chunks(curve.scalar_len()).collect(),
        None => vec![&public],
    };
    fields(&public.into_iter().chain(secret).collect::<Vec<_>>())
}

pub(super) fn generate(given: &Given<'_>, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let kind = given.kind(0)?;
    let private = Secret::from(match (kind, curve(kind)) {
        (_, Some(curve)) => {
            let bytes = Secret::from(random.array::<RANDOM_LEN>()?.to_vec());
            let key = EcPrivateKey::from_random(curve, &bytes[..curve.scalar_len() + 8]);
            key.map_err(|_| Error::Random)?.to_bytes()
        }
        (Kind::Rsa, _) => rsa_generate(given.number(1), random)?,
        _ => random.array::<32>()?.to_vec(),
    });
    let public = public_of(kind, &private)?;
    fields(&[&private, &public])
}

fn rsa_generate(bits: usize, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let size = match bits {
        2048 => KeySize::Bits2048,
        3072 => KeySize::Bits3072,
        4096 => KeySize::Bits4096,
        _ => return Err(Error::Input("a new key of RSA has 2048, 3072 or 4096 bits")),
    };
    let key = PrivateKey::generate_rsa(size, |bytes: &mut [u8]| random.fill(bytes)).map_err(|error| match error {
        GenerateError::Random(error) => error,
        GenerateError::NoPrime => Error::Random,
    })?;
    of_private(Kind::Rsa, &Secret::from(key.to_pkcs8()))
}
