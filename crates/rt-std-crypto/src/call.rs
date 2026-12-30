//! The functions of `rt:crypto` by their number, as `std/crypto/native.ts` asks for them: the data comes in parts, the
//! lengths and the choices are numbers, and the answer is bytes.

use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::random::Pool;
use crate::{Error, Secret, aead, hash, hmac, kdf, keys, sign, subtle, x25519};

/// What the program asks for. Its number is the place in [`Operation::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// The hash of the data; the algorithm.
    Hash,
    /// BLAKE3 of the data, with the key that follows it when there is one; the length.
    Blake3,
    /// The HMAC of a key and the data; the algorithm.
    HmacSign,
    /// Whether the third part is the HMAC of the others; the algorithm.
    HmacVerify,
    /// The ciphertext of a key, a nonce, the plaintext and what goes with it; the algorithm.
    AeadEncrypt,
    /// The plaintext of a key, a nonce, the ciphertext and what goes with it; the algorithm.
    AeadDecrypt,
    /// The token of a key, the plaintext and what goes with it.
    AeadSeal,
    /// The plaintext of a key, a token and what goes with it.
    AeadOpen,
    /// The public key of a secret one.
    Ed25519Public,
    /// The signature of a secret key and the message.
    Ed25519Sign,
    /// Whether the third part is a signature of the public key and the message.
    Ed25519Verify,
    /// The signature of a private key in PEM and the message; the curve.
    EcdsaSign,
    /// Whether the third part is a signature of the public key in PEM and the message; the curve.
    EcdsaVerify,
    /// The signature of a private key in PEM and the message; the scheme.
    RsaSign,
    /// Whether the third part is a signature of the public key in PEM and the message; the scheme.
    RsaVerify,
    /// The key of another one, a salt and a context; the hash and the length.
    Hkdf,
    /// The key of a password and a salt; the hash, the iterations and the length.
    Pbkdf2,
    /// The key of a password and a salt; the memory, the iterations, the lanes and the length.
    Argon2id,
    /// The public key of a secret one.
    X25519Public,
    /// The shared secret of a secret key and the public one of the other side.
    X25519Agree,
    /// Random bytes; how many.
    RandomBytes,
    /// A random number in 8 bytes, the lowest first; the least one and the one after the last.
    RandomInt,
    /// A random token; how many bytes.
    RandomToken,
    /// A UUID; its version.
    RandomUuid,
    /// The blocks of a text in PEM: the length of the label in 4 bytes, the lowest first, the label, and the same for
    /// the contents.
    ParsePem,
    /// A new private key in PEM and its public one after it; the curve.
    GenerateEcdsa,
    /// The same for RSA; the bits.
    GenerateRsa,
    /// The HMAC-SHA1 of a key and the data, which only the codes of authenticator apps use.
    HmacSha1,
    /// The bcrypt hash of a password and a salt; the cost.
    Bcrypt,
    /// The scrypt key of a password and a salt; the logarithm of the cost, the size of the block, the lanes and the length.
    Scrypt,
    /// What `crypto.subtle` asks for; the number of an operation of [`subtle`], and its own numbers.
    Subtle,
    /// The random key of the process: 32 bytes, the same on every core.
    ProcessKey,
}

impl Operation {
    /// Every operation, in the order of its number.
    pub const ALL: [Self; 32] = [
        Self::Hash,
        Self::Blake3,
        Self::HmacSign,
        Self::HmacVerify,
        Self::AeadEncrypt,
        Self::AeadDecrypt,
        Self::AeadSeal,
        Self::AeadOpen,
        Self::Ed25519Public,
        Self::Ed25519Sign,
        Self::Ed25519Verify,
        Self::EcdsaSign,
        Self::EcdsaVerify,
        Self::RsaSign,
        Self::RsaVerify,
        Self::Hkdf,
        Self::Pbkdf2,
        Self::Argon2id,
        Self::X25519Public,
        Self::X25519Agree,
        Self::RandomBytes,
        Self::RandomInt,
        Self::RandomToken,
        Self::RandomUuid,
        Self::ParsePem,
        Self::GenerateEcdsa,
        Self::GenerateRsa,
        Self::HmacSha1,
        Self::Bcrypt,
        Self::Scrypt,
        Self::Subtle,
        Self::ProcessKey,
    ];

    /// The place of the part that is a secret key or a password, if any.
    #[must_use]
    pub fn secret_part(self) -> Option<usize> {
        match self {
            Self::Blake3 => Some(1),
            Self::HmacSign
            | Self::HmacVerify
            | Self::AeadEncrypt
            | Self::AeadDecrypt
            | Self::AeadSeal
            | Self::AeadOpen
            | Self::Ed25519Public
            | Self::Ed25519Sign
            | Self::EcdsaSign
            | Self::RsaSign
            | Self::Hkdf
            | Self::Pbkdf2
            | Self::Argon2id
            | Self::X25519Public
            | Self::X25519Agree
            | Self::ParsePem
            | Self::HmacSha1
            | Self::Bcrypt
            | Self::Scrypt
            | Self::Subtle => Some(0),
            _ => None,
        }
    }

    /// Whether the answer has a key, or bytes that may become one.
    #[must_use]
    pub fn gives_secret(self) -> bool {
        matches!(
            self,
            Self::Hkdf
                | Self::Pbkdf2
                | Self::Argon2id
                | Self::X25519Agree
                | Self::RandomBytes
                | Self::ParsePem
                | Self::GenerateEcdsa
                | Self::GenerateRsa
                | Self::Bcrypt
                | Self::Scrypt
                | Self::Subtle
                | Self::ProcessKey
        )
    }
}

/// What an operation reads.
#[derive(Clone, Copy, Debug)]
pub struct Arguments<'a> {
    /// The data, in the order that the operation says.
    pub parts: &'a [&'a [u8]],
    /// The numbers, after the data.
    pub numbers: &'a [i64],
    /// The memory that Argon2id and scrypt may use, in KiB.
    pub memory_kib: u32,
}

impl Arguments<'_> {
    /// The part `at`; nothing when there is none.
    fn part(&self, at: usize) -> &[u8] {
        self.parts.get(at).copied().unwrap_or_default()
    }

    /// The part `at`, a text. One that is not UTF-8 is no PEM and no token.
    fn text(&self, at: usize) -> &str {
        str::from_utf8(self.part(at)).unwrap_or_default()
    }

    /// The number `at`; 0 when there is none.
    fn number(&self, at: usize) -> i64 {
        self.numbers.get(at).copied().unwrap_or_default()
    }

    /// The number `at` as a length. A negative one is over every limit.
    fn length(&self, at: usize) -> usize {
        usize::try_from(self.number(at)).unwrap_or(usize::MAX)
    }

    /// The number `at` as a count. A negative one is 0, which every operation refuses.
    fn count(&self, at: usize) -> u32 {
        u32::try_from(self.number(at).max(0)).unwrap_or(u32::MAX)
    }

    /// The choice of `all` whose place is the number `at`.
    fn choice<T: Copy>(&self, at: usize, all: &[T]) -> Result<T, Error> {
        all.get(self.length(at)).copied().ok_or(Error::Input("an algorithm that does not exist"))
    }
}

/// The length of the key of the process.
const KEY_LEN: usize = 32;
const HASHES: [hash::Algorithm; 4] =
    [hash::Algorithm::Sha256, hash::Algorithm::Sha384, hash::Algorithm::Sha512, hash::Algorithm::Blake3];
const MACS: [hmac::Algorithm; 3] = [hmac::Algorithm::Sha256, hmac::Algorithm::Sha384, hmac::Algorithm::Sha512];
const CIPHERS: [aead::Algorithm; 4] = [
    aead::Algorithm::Aes256Gcm,
    aead::Algorithm::Aes128Gcm,
    aead::Algorithm::ChaCha20Poly1305,
    aead::Algorithm::XChaCha20Poly1305,
];
const CURVES: [keys::Curve; 2] = [keys::Curve::P256, keys::Curve::P384];
const SCHEMES: [sign::RsaScheme; 2] = [sign::RsaScheme::Pkcs1Sha256, sign::RsaScheme::PssSha256];
const DERIVATIONS: [kdf::Hash; 2] = [kdf::Hash::Sha256, kdf::Hash::Sha512];

/// The hash algorithm with the number `number`, in the order of `std/crypto/native.ts`.
#[must_use]
pub fn hash_algorithm(number: i64) -> Option<hash::Algorithm> {
    HASHES.get(usize::try_from(number).ok()?).copied()
}

/// Runs `operation`.
///
/// # Errors
///
/// Those of the function that it is.
pub fn run(operation: Operation, given: &Arguments<'_>, random: &mut Pool) -> Result<Secret, Error> {
    use Operation as Op;
    let bytes = match operation {
        Op::Hash => hash::hash(given.choice(0, &HASHES)?, given.part(0)),
        Op::Blake3 => hash::blake3(given.part(0), given.parts.get(1).copied(), given.length(0))?,
        Op::HmacSign => hmac::sign(given.choice(0, &MACS)?, given.part(0), given.part(1)),
        Op::HmacVerify => answer(hmac::verify(given.choice(0, &MACS)?, given.part(0), given.part(1), given.part(2))),
        Op::AeadEncrypt | Op::AeadDecrypt | Op::AeadSeal | Op::AeadOpen => return encryption(operation, given, random),
        Op::Subtle => return subtle::run(given.parts, given.numbers, random),
        Op::HmacSha1 => hmac::sha1(given.part(0), given.part(1)),
        Op::Hkdf | Op::Pbkdf2 | Op::Argon2id | Op::Bcrypt | Op::Scrypt => return derivation(operation, given),
        Op::X25519Public => x25519::public(given.part(0))?.to_vec(),
        Op::X25519Agree => return x25519::agree(given.part(0), given.part(1)),
        Op::ProcessKey => process_key(random)?.to_vec(),
        Op::RandomBytes => random.bytes(given.length(0))?,
        Op::RandomInt => random.int(given.number(0), given.number(1))?.to_le_bytes().to_vec(),
        Op::RandomToken => random.token(given.length(0))?.into_bytes(),
        Op::RandomUuid if given.number(0) == 7 => random.uuid_v7(now())?.into_bytes(),
        Op::RandomUuid => random.uuid_v4()?.into_bytes(),
        Op::ParsePem => return blocks(given.text(0)),
        Op::GenerateEcdsa => return Ok(pair(&keys::generate_ecdsa(given.choice(0, &CURVES)?, random)?)),
        Op::GenerateRsa => return Ok(pair(&keys::generate_rsa(rsa_size(given.number(0))?, random)?)),
        _ => signature(operation, given, random)?,
    };
    Ok(bytes.into())
}

/// The key of [`Operation::ProcessKey`]. Of two cores that ask at once, both get the one that came first.
fn process_key(random: &mut Pool) -> Result<&'static [u8; KEY_LEN], Error> {
    static KEY: OnceLock<[u8; KEY_LEN]> = OnceLock::new();
    if let Some(key) = KEY.get() {
        return Ok(key);
    }
    let mut key = [0; KEY_LEN];
    random.fill(&mut key)?;
    Ok(KEY.get_or_init(|| key))
}

/// The operations of `aead`.
fn encryption(operation: Operation, given: &Arguments<'_>, random: &mut Pool) -> Result<Secret, Error> {
    let (key, second, third, last) = (given.part(0), given.part(1), given.part(2), given.part(3));
    let bytes = match operation {
        Operation::AeadEncrypt => aead::encrypt(given.choice(0, &CIPHERS)?, key, second, third, last)?,
        Operation::AeadDecrypt => aead::decrypt(given.choice(0, &CIPHERS)?, key, second, third, last)?,
        Operation::AeadSeal => aead::seal(key, second, third, random)?.into_bytes(),
        _ => aead::open(key, given.text(1), third)?,
    };
    Ok(bytes.into())
}

/// The operations of `kdf`.
fn derivation(operation: Operation, given: &Arguments<'_>) -> Result<Secret, Error> {
    let (from, salt) = (given.part(0), given.part(1));
    match operation {
        Operation::Hkdf => kdf::hkdf(given.choice(0, &DERIVATIONS)?, from, salt, given.part(2), given.length(1)),
        Operation::Pbkdf2 => kdf::pbkdf2(given.choice(0, &DERIVATIONS)?, from, salt, given.count(1), given.length(2)),
        Operation::Bcrypt => kdf::bcrypt(from, salt, given.count(0)),
        Operation::Scrypt => {
            let log_n = u8::try_from(given.count(0)).unwrap_or(u8::MAX);
            let params = kdf::ScryptParams { log_n, r: given.count(1), p: given.count(2) };
            kdf::scrypt(from, salt, params, given.length(3), given.memory_kib)
        }
        _ => {
            let params =
                kdf::Params { memory_kib: given.count(0), iterations: given.count(1), parallelism: given.count(2) };
            kdf::argon2id(from, salt, params, given.length(3), given.memory_kib)
        }
    }
}

/// The operations of `sign`.
fn signature(operation: Operation, given: &Arguments<'_>, random: &mut Pool) -> Result<Vec<u8>, Error> {
    let (key, message, signature) = (given.part(0), given.part(1), given.part(2));
    Ok(match operation {
        Operation::Ed25519Public => sign::ed25519_public(key)?.to_vec(),
        Operation::Ed25519Sign => sign::ed25519_sign(key, message)?.to_vec(),
        Operation::Ed25519Verify => answer(sign::ed25519_verify(key, message, signature)?),
        Operation::EcdsaSign => sign::ecdsa_sign(given.choice(0, &CURVES)?, given.text(0), message)?,
        Operation::EcdsaVerify => {
            answer(sign::ecdsa_verify(given.choice(0, &CURVES)?, given.text(0), message, signature)?)
        }
        Operation::RsaSign => sign::rsa_sign(given.choice(0, &SCHEMES)?, given.text(0), message, random)?,
        _ => answer(sign::rsa_verify(given.choice(0, &SCHEMES)?, given.text(0), message, signature)?),
    })
}

/// A yes or a no, as one byte.
fn answer(is_so: bool) -> Vec<u8> {
    vec![u8::from(is_so)]
}

/// The time since 1970; none for a clock before it.
fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn rsa_size(bits: i64) -> Result<keys::KeySize, Error> {
    match bits {
        2048 => Ok(keys::KeySize::Bits2048),
        3072 => Ok(keys::KeySize::Bits3072),
        4096 => Ok(keys::KeySize::Bits4096),
        _ => Err(Error::Input("an RSA key has 2048, 3072 or 4096 bits")),
    }
}

fn pair(pair: &keys::PemPair) -> Secret {
    [&pair.private[..], pair.public.as_bytes()].concat().into()
}

/// The blocks of a text in PEM, as [`Operation::ParsePem`] says.
fn blocks(text: &str) -> Result<Secret, Error> {
    let blocks = keys::parse_pem(text)?;
    let fields = || blocks.iter().flat_map(|block| [block.label.as_bytes(), &block.der[..]]);
    // All the room at once: a vector that grows leaves copies of the keys behind.
    let mut out = Vec::with_capacity(fields().map(|field| size_of::<u32>() + field.len()).sum());
    for field in fields() {
        let length = u32::try_from(field.len()).map_err(|_| Error::Key("a block of PEM over 4 GiB"))?;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(field);
    }
    Ok(out.into())
}
