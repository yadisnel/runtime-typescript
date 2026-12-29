//! `subtle`: what `crypto.subtle` of the web standards (021 FR-009) asks for, over the same primitives as `rt:crypto`.
//! `std/web/crypto.ts` checks the parameters and the uses of a key; here a key is only its material:
//!
//! - of a secret key, its bytes;
//! - of a public one, the point of the curve, the 32 bytes of Curve25519 or the `RSAPublicKey` of PKCS #1;
//! - of a private one, the scalar of the curve, the 32 bytes of Curve25519 or the `RSAPrivateKey` of PKCS #1.
//!
//! [`Error::Key`] is the `DataError` of the standard, and the others its `OperationError`.

mod ciphers;
mod derivation;
mod keys;
mod signatures;

use rt_crypto::HashAlgorithm;

use crate::random::Pool;
use crate::{Error, Secret};

/// What the program asks for. Its number is the place in [`Operation::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// The hash of the data; the hash.
    Digest,
    /// The HMAC of a key and the data; the hash.
    HmacSign,
    /// Whether the third part is the HMAC of the others; the hash.
    HmacVerify,
    /// The ciphertext of a key, the vector or the counter, the plaintext and what goes with it; the mode, and the bits of
    /// the tag or of the counter.
    AesEncrypt,
    /// The plaintext of the same with the ciphertext.
    AesDecrypt,
    /// The signature of a private key and the message; the kind of the key, the hash, the padding of RSA and the length
    /// of its salt.
    Sign,
    /// Whether the third part is a signature of the public key and the message; the same numbers.
    Verify,
    /// The ciphertext of a public key of RSA, the message and the label; the hash.
    RsaEncrypt,
    /// The message of a private key of RSA, the ciphertext and the label; the hash.
    RsaDecrypt,
    /// The bytes of a key, a salt and a context; the hash and how many.
    Hkdf,
    /// The bytes of a password and a salt; the hash, the iterations and how many.
    Pbkdf2,
    /// The shared secret of a private key and the public one of the other side; the kind.
    Agree,
    /// A new private key and its public one, as fields; the kind and the bits of RSA.
    Generate,
    /// The material of a key in a format; the format and the kind.
    Import,
    /// A key in a format; the same numbers.
    Export,
    /// The material of a key whose numbers are the parts; the kind and whether it is private.
    ImportFields,
    /// The numbers of a key, as fields; the same numbers.
    ExportFields,
}

impl Operation {
    /// Every operation, in the order of its number.
    pub const ALL: [Self; 17] = [
        Self::Digest,
        Self::HmacSign,
        Self::HmacVerify,
        Self::AesEncrypt,
        Self::AesDecrypt,
        Self::Sign,
        Self::Verify,
        Self::RsaEncrypt,
        Self::RsaDecrypt,
        Self::Hkdf,
        Self::Pbkdf2,
        Self::Agree,
        Self::Generate,
        Self::Import,
        Self::Export,
        Self::ImportFields,
        Self::ExportFields,
    ];
}

/// The keys that are no bytes of any length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Rsa,
    P256,
    P384,
    Ed25519,
    X25519,
}

const KINDS: [Kind; 5] = [Kind::Rsa, Kind::P256, Kind::P384, Kind::Ed25519, Kind::X25519];
const HASHES: [HashAlgorithm; 4] =
    [HashAlgorithm::Sha1, HashAlgorithm::Sha256, HashAlgorithm::Sha384, HashAlgorithm::Sha512];

/// What an operation reads.
#[derive(Clone, Copy)]
struct Given<'a> {
    parts: &'a [&'a [u8]],
    numbers: &'a [i64],
}

impl<'a> Given<'a> {
    /// The part `at`; nothing when there is none.
    fn part(&self, at: usize) -> &'a [u8] {
        self.parts.get(at).copied().unwrap_or_default()
    }

    /// The number `at`, which the library checked. A negative one is over every limit.
    fn number(&self, at: usize) -> usize {
        usize::try_from(self.numbers.get(at).copied().unwrap_or_default()).unwrap_or(usize::MAX)
    }

    /// The choice of `all` whose place is the number `at`.
    fn choice<T: Copy>(&self, at: usize, all: &[T]) -> Result<T, Error> {
        all.get(self.number(at)).copied().ok_or(Error::Input("an algorithm that does not exist"))
    }

    fn hash(&self, at: usize) -> Result<HashAlgorithm, Error> {
        self.choice(at, &HASHES)
    }

    fn kind(&self, at: usize) -> Result<Kind, Error> {
        self.choice(at, &KINDS)
    }
}

/// A yes or a no, as one byte.
fn answer(is_so: bool) -> Vec<u8> {
    vec![u8::from(is_so)]
}

/// Some bytes one after the other, each after its length in 4 bytes, the lowest first.
fn fields(all: &[&[u8]]) -> Result<Vec<u8>, Error> {
    // All the room at once: a vector that grows leaves copies of the keys behind.
    let mut out = Vec::with_capacity(all.iter().map(|field| size_of::<u32>() + field.len()).sum());
    for field in all {
        let length = u32::try_from(field.len()).map_err(|_| Error::Input("a field over 4 GiB"))?;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(field);
    }
    Ok(out)
}

/// Runs the operation whose number is the first of `numbers`, with the others.
///
/// # Errors
///
/// [`Error::Key`] for a key that is malformed or of another kind, [`Error::Auth`] for data that the key did not make,
/// [`Error::Input`] for the other arguments and [`Error::Random`].
pub fn run(parts: &[&[u8]], numbers: &[i64], random: &mut Pool) -> Result<Secret, Error> {
    let (operation, numbers) = numbers.split_first().ok_or(Error::Input("no operation"))?;
    let known = usize::try_from(*operation).ok().and_then(|at| Operation::ALL.get(at));
    let given = &Given { parts, numbers };
    let bytes = match known.ok_or(Error::Input("an operation that does not exist"))? {
        Operation::Digest => given.hash(0)?.hash(given.part(0)).as_ref().to_vec(),
        Operation::HmacSign => signatures::hmac(given)?,
        Operation::HmacVerify => answer(rt_crypto::ct::ct_eq(&signatures::hmac(given)?, given.part(2))),
        Operation::AesEncrypt => ciphers::encrypt(given)?,
        Operation::AesDecrypt => ciphers::decrypt(given)?,
        Operation::Sign => signatures::sign(given, random)?,
        Operation::Verify => answer(signatures::verify(given)?),
        Operation::RsaEncrypt => ciphers::rsa_encrypt(given, random)?,
        Operation::RsaDecrypt => ciphers::rsa_decrypt(given)?,
        Operation::Hkdf => derivation::hkdf(given)?,
        Operation::Pbkdf2 => derivation::pbkdf2(given)?,
        Operation::Agree => derivation::agree(given)?,
        Operation::Generate => keys::generate(given, random)?,
        Operation::Import => keys::import(given)?,
        Operation::Export => keys::export(given)?,
        Operation::ImportFields => keys::import_fields(given)?,
        Operation::ExportFields => keys::export_fields(given)?,
    };
    Ok(bytes.into())
}
