//! `keys`: PEM files and new keys of ECDSA and RSA.

use rt_crypto::ec::NamedCurve;
use rt_crypto::rsa::GenerateError;
use rt_x509::PrivateKey;
use rt_x509::pem::{self, Block, label};

use crate::random::Pool;
use crate::{Error, Secret};

pub use rt_crypto::rsa::KeySize;

/// The random bytes that choose a key of P-384, 8 more than the key: a longer number has less bias.
const RANDOM_LEN: usize = 56;

/// A curve of ECDSA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// P-256, with SHA-256.
    P256,
    /// P-384, with SHA-384.
    P384,
}

impl Curve {
    pub(crate) fn named(self) -> NamedCurve {
        match self {
            Curve::P256 => NamedCurve::P256,
            Curve::P384 => NamedCurve::P384,
        }
    }
}

/// A new pair of keys in PEM.
#[derive(Clone, Debug)]
pub struct PemPair {
    /// The private key, in PKCS #8.
    pub private: Secret,
    /// The public key, as a `SubjectPublicKeyInfo`.
    pub public: String,
}

impl From<PrivateKey> for PemPair {
    fn from(key: PrivateKey) -> Self {
        let der = Secret::from(key.to_pkcs8());
        Self {
            private: pem::encode(label::PRIVATE_KEY, &der).into_bytes().into(),
            public: pem::encode(label::PUBLIC_KEY, &key.public_key().to_spki()),
        }
    }
}

/// The blocks of `text`, with their labels and contents. The text outside them does not count, so a text without blocks
/// gives none.
///
/// # Errors
///
/// [`Error::Key`] for a block without its end or without contents, or with other characters than base64.
pub fn parse_pem(text: &str) -> Result<Vec<Block>, Error> {
    pem::parse_all(text).map_err(|_| Error::Key("malformed PEM"))
}

/// A new key of ECDSA.
///
/// # Errors
///
/// [`Error::Random`].
pub fn generate_ecdsa(curve: Curve, random: &mut Pool) -> Result<PemPair, Error> {
    let curve = curve.named();
    let bytes = Secret::from(random.array::<RANDOM_LEN>()?.to_vec());
    let bytes = &bytes[..curve.scalar_len() + 8];
    PrivateKey::generate_ec(curve, bytes).map(PemPair::from).map_err(|_| Error::Random)
}

/// A new key of RSA with the public exponent 65537. It is slow.
///
/// # Errors
///
/// [`Error::Random`].
pub fn generate_rsa(size: KeySize, random: &mut Pool) -> Result<PemPair, Error> {
    let key = PrivateKey::generate_rsa(size, |bytes: &mut [u8]| random.fill(bytes));
    key.map(PemPair::from).map_err(|error| match error {
        GenerateError::Random(error) => error,
        GenerateError::NoPrime => Error::Random,
    })
}
