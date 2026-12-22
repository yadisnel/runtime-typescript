//! Keys and signature algorithms: `SubjectPublicKeyInfo` (RFC 5280, 5480, 8410), private keys in
//! PKCS #8 (RFC 5958), SEC 1 and PKCS #1 (RFC 8017), PKCS #8 encrypted with PBES2 (RFC 8018), and
//! the `AlgorithmIdentifier`s of RSA PKCS #1 v1.5, RSASSA-PSS (RFC 4055), ECDSA (RFC 5758) and
//! Ed25519 (RFC 8410).

use rt_crypto::aes::Aes;
use rt_crypto::curve25519::{Ed25519KeyPair, ed25519_verify};
use rt_crypto::ec::{self, EcPrivateKey, NamedCurve};
use rt_crypto::modes;
use rt_crypto::pbkdf2::pbkdf2;
use rt_crypto::rsa::{RsaPrivateKey, RsaPublicKey};
use rt_crypto::sha512::{Sha384, Sha512};
use rt_crypto::{HashAlgorithm, Sha1, Sha256};

use crate::Error;
use crate::der::{self, tag};
use crate::oid;
use crate::pem;

mod generate;
mod legacy;

/// Default salt length of RSASSA-PSS parameters (RFC 4055).
const PSS_DEFAULT_SALT: u64 = 20;
/// Largest PBKDF2 iteration count accepted when decrypting a key (bounds the work an attacker
/// controlled file can ask for).
pub const MAX_PBKDF2_ITERATIONS: u64 = 10_000_000;

/// A signature algorithm of certificates, CRLs and CSRs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignatureAlgorithm {
    /// RSASSA-PKCS1-v1_5 with the hash.
    RsaPkcs1(HashAlgorithm),
    /// RSASSA-PSS with the hash, MGF1 of the same hash and the salt length.
    RsaPss {
        /// The message hash and the MGF1 hash.
        hash: HashAlgorithm,
        /// The salt length in bytes.
        salt_len: usize,
    },
    /// ECDSA with the hash.
    Ecdsa(HashAlgorithm),
    /// Ed25519.
    Ed25519,
}

fn hash_from_oid(o: &[u8]) -> Result<HashAlgorithm, Error> {
    Ok(match o {
        oid::SHA1 => HashAlgorithm::Sha1,
        oid::SHA224 => HashAlgorithm::Sha224,
        oid::SHA256 => HashAlgorithm::Sha256,
        oid::SHA384 => HashAlgorithm::Sha384,
        oid::SHA512 => HashAlgorithm::Sha512,
        _ => return Err(Error::UnsupportedAlgorithm),
    })
}

fn hash_oid(h: HashAlgorithm) -> &'static [u8] {
    match h {
        HashAlgorithm::Sha1 => oid::SHA1,
        HashAlgorithm::Sha224 => oid::SHA224,
        HashAlgorithm::Sha256 => oid::SHA256,
        HashAlgorithm::Sha384 => oid::SHA384,
        HashAlgorithm::Sha512 => oid::SHA512,
    }
}

/// Reads a hash `AlgorithmIdentifier` whose parameters are absent or NULL.
fn read_hash_alg(data: &[u8]) -> Result<HashAlgorithm, Error> {
    let mut r = der::Reader::new(data);
    let h = hash_from_oid(der::oid(r.read(tag::OID)?)?)?;
    if r.peek_tag() == Some(tag::NULL) {
        der::read_single(r.read_any()?.raw, tag::NULL)
            .and_then(|t| if t.value.is_empty() { Ok(()) } else { Err(Error::Der) })?;
    }
    r.finish()?;
    Ok(h)
}

/// Absent or NULL parameters, as RFC 4055 and 8017 allow for the PKCS #1 algorithms.
fn null_or_absent(r: &mut der::Reader<'_>) -> Result<(), Error> {
    if let Some(v) = r.read_optional(tag::NULL)?
        && !v.is_empty()
    {
        return Err(Error::Der);
    }
    r.finish()
}

/// The hash, also that of MGF1, and the salt length of `RSASSA-PSS-params`.
fn parse_pss_params(data: &[u8]) -> Result<(HashAlgorithm, usize), Error> {
    let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    let mut hash = HashAlgorithm::Sha1;
    if let Some(v) = r.read_optional(tag::context(0))? {
        hash = read_hash_alg(der::read_single(v, tag::SEQUENCE)?.value)?;
    }
    let mut mgf_hash = HashAlgorithm::Sha1;
    if let Some(v) = r.read_optional(tag::context(1))? {
        let mut m = der::Reader::new(der::read_single(v, tag::SEQUENCE)?.value);
        if der::oid(m.read(tag::OID)?)? != oid::MGF1 {
            return Err(Error::UnsupportedAlgorithm);
        }
        mgf_hash = read_hash_alg(m.read(tag::SEQUENCE)?)?;
        m.finish()?;
    }
    let mut salt = PSS_DEFAULT_SALT;
    if let Some(v) = r.read_optional(tag::context(2))? {
        salt = der::small_unsigned(der::read_single(v, tag::INTEGER)?.value)?;
    }
    if let Some(v) = r.read_optional(tag::context(3))?
        && der::small_unsigned(der::read_single(v, tag::INTEGER)?.value)? != 1
    {
        return Err(Error::UnsupportedAlgorithm);
    }
    r.finish()?;
    if mgf_hash != hash {
        return Err(Error::UnsupportedAlgorithm);
    }
    let salt_len = usize::try_from(salt).map_err(|_| Error::Der)?;
    Ok((hash, salt_len))
}

impl SignatureAlgorithm {
    /// Parses the contents of an `AlgorithmIdentifier` SEQUENCE.
    ///
    /// # Errors
    ///
    /// [`Error::Der`] for a malformed identifier, and [`Error::UnsupportedAlgorithm`] for one this crate
    /// does not implement.
    pub fn from_der(value: &[u8]) -> Result<SignatureAlgorithm, Error> {
        let mut r = der::Reader::new(value);
        let o = der::oid(r.read(tag::OID)?)?;
        let rsa = |h| -> Result<SignatureAlgorithm, Error> {
            null_or_absent(&mut r.clone())?;
            Ok(SignatureAlgorithm::RsaPkcs1(h))
        };
        let bare = |alg| -> Result<SignatureAlgorithm, Error> {
            r.finish()?;
            Ok(alg)
        };
        match o {
            oid::SHA1_WITH_RSA => rsa(HashAlgorithm::Sha1),
            oid::SHA224_WITH_RSA => rsa(HashAlgorithm::Sha224),
            oid::SHA256_WITH_RSA => rsa(HashAlgorithm::Sha256),
            oid::SHA384_WITH_RSA => rsa(HashAlgorithm::Sha384),
            oid::SHA512_WITH_RSA => rsa(HashAlgorithm::Sha512),
            oid::RSASSA_PSS => {
                let params = r.read_any()?;
                r.finish()?;
                let (hash, salt_len) = parse_pss_params(params.raw)?;
                Ok(SignatureAlgorithm::RsaPss { hash, salt_len })
            }
            oid::ECDSA_SHA1 => bare(SignatureAlgorithm::Ecdsa(HashAlgorithm::Sha1)),
            oid::ECDSA_SHA224 => bare(SignatureAlgorithm::Ecdsa(HashAlgorithm::Sha224)),
            oid::ECDSA_SHA256 => bare(SignatureAlgorithm::Ecdsa(HashAlgorithm::Sha256)),
            oid::ECDSA_SHA384 => bare(SignatureAlgorithm::Ecdsa(HashAlgorithm::Sha384)),
            oid::ECDSA_SHA512 => bare(SignatureAlgorithm::Ecdsa(HashAlgorithm::Sha512)),
            oid::ED25519 => bare(SignatureAlgorithm::Ed25519),
            _ => Err(Error::UnsupportedAlgorithm),
        }
    }

    /// The `AlgorithmIdentifier` SEQUENCE.
    #[must_use]
    pub fn to_der(self) -> Vec<u8> {
        match self {
            SignatureAlgorithm::RsaPkcs1(h) => {
                let o = match h {
                    HashAlgorithm::Sha1 => oid::SHA1_WITH_RSA,
                    HashAlgorithm::Sha224 => oid::SHA224_WITH_RSA,
                    HashAlgorithm::Sha256 => oid::SHA256_WITH_RSA,
                    HashAlgorithm::Sha384 => oid::SHA384_WITH_RSA,
                    HashAlgorithm::Sha512 => oid::SHA512_WITH_RSA,
                };
                der::sequence(&[&der::object_id(o), &der::null()])
            }
            SignatureAlgorithm::RsaPss { hash, salt_len } => {
                let h = der::sequence(&[&der::object_id(hash_oid(hash))]);
                let mgf = der::sequence(&[&der::object_id(oid::MGF1), &h]);
                let params = der::sequence(&[
                    &der::tlv(tag::context(0), &h),
                    &der::tlv(tag::context(1), &mgf),
                    &der::tlv(tag::context(2), &der::small_integer(salt_len as u64)),
                ]);
                der::sequence(&[&der::object_id(oid::RSASSA_PSS), &params])
            }
            SignatureAlgorithm::Ecdsa(h) => {
                let o = match h {
                    HashAlgorithm::Sha1 => oid::ECDSA_SHA1,
                    HashAlgorithm::Sha224 => oid::ECDSA_SHA224,
                    HashAlgorithm::Sha256 => oid::ECDSA_SHA256,
                    HashAlgorithm::Sha384 => oid::ECDSA_SHA384,
                    HashAlgorithm::Sha512 => oid::ECDSA_SHA512,
                };
                der::sequence(&[&der::object_id(o)])
            }
            SignatureAlgorithm::Ed25519 => der::sequence(&[&der::object_id(oid::ED25519)]),
        }
    }
}

/// A public key of a certificate or CSR.
#[derive(Clone, Debug)]
pub enum PublicKey {
    /// RSA.
    Rsa(RsaPublicKey),
    /// RSA restricted to RSASSA-PSS (RFC 4055, 3.1).
    RsaPss {
        /// The key.
        key: RsaPublicKey,
        /// The hash and the shortest salt its signatures take, when the key names them.
        limits: Option<(HashAlgorithm, usize)>,
    },
    /// ECDSA or ECDH on a NIST curve, as an uncompressed point.
    Ec {
        /// The curve.
        curve: NamedCurve,
        /// The point `04 ‖ x ‖ y`.
        point: Vec<u8>,
    },
    /// Ed25519.
    Ed25519([u8; 32]),
}

fn curve_from_oid(o: &[u8]) -> Result<NamedCurve, Error> {
    match o {
        oid::P256 => Ok(NamedCurve::P256),
        oid::P384 => Ok(NamedCurve::P384),
        oid::P521 => Ok(NamedCurve::P521),
        _ => Err(Error::UnsupportedAlgorithm),
    }
}

fn curve_oid(c: NamedCurve) -> &'static [u8] {
    match c {
        NamedCurve::P256 => oid::P256,
        NamedCurve::P384 => oid::P384,
        NamedCurve::P521 => oid::P521,
    }
}

fn parse_rsa_public(data: &[u8]) -> Result<RsaPublicKey, Error> {
    let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    let n = der::unsigned(r.read(tag::INTEGER)?)?;
    let e = der::unsigned(r.read(tag::INTEGER)?)?;
    r.finish()?;
    RsaPublicKey::new(n, e).map_err(|_| Error::InvalidKey)
}

impl PublicKey {
    /// Parses a DER `SubjectPublicKeyInfo`.
    ///
    /// # Errors
    ///
    /// [`Error::Der`] for a malformed key, [`Error::UnsupportedAlgorithm`] for an unknown key type or
    /// curve, and [`Error::InvalidKey`] for a key that is not valid for its algorithm.
    pub fn from_spki(data: &[u8]) -> Result<PublicKey, Error> {
        let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
        let alg = r.read(tag::SEQUENCE)?;
        let key = der::octet_aligned_bits(r.read(tag::BIT_STRING)?)?;
        r.finish()?;
        let mut a = der::Reader::new(alg);
        match der::oid(a.read(tag::OID)?)? {
            oid::RSA_ENCRYPTION => {
                null_or_absent(&mut a)?;
                Ok(PublicKey::Rsa(parse_rsa_public(key)?))
            }
            oid::RSASSA_PSS => {
                let limits =
                    if a.is_empty() { None } else { Some(parse_pss_params(a.read_any()?.raw)?) };
                a.finish()?;
                Ok(PublicKey::RsaPss { key: parse_rsa_public(key)?, limits })
            }
            oid::EC_PUBLIC_KEY => {
                let curve = curve_from_oid(der::oid(a.read(tag::OID)?)?)?;
                a.finish()?;
                let len = 1 + 2 * curve.scalar_len();
                if key.len() != len || key[0] != 0x04 {
                    return Err(Error::InvalidKey);
                }
                Ok(PublicKey::Ec { curve, point: key.to_vec() })
            }
            oid::ED25519 => {
                a.finish()?;
                let k: [u8; 32] = key.try_into().map_err(|_| Error::InvalidKey)?;
                Ok(PublicKey::Ed25519(k))
            }
            _ => Err(Error::UnsupportedAlgorithm),
        }
    }

    /// The DER `SubjectPublicKeyInfo`.
    #[must_use]
    pub fn to_spki(&self) -> Vec<u8> {
        let alg = match self {
            PublicKey::Rsa(_) => {
                der::sequence(&[&der::object_id(oid::RSA_ENCRYPTION), &der::null()])
            }
            PublicKey::RsaPss { limits: None, .. } => {
                der::sequence(&[&der::object_id(oid::RSASSA_PSS)])
            }
            PublicKey::RsaPss { limits: Some((hash, salt_len)), .. } => {
                SignatureAlgorithm::RsaPss { hash: *hash, salt_len: *salt_len }.to_der()
            }
            PublicKey::Ec { curve, .. } => der::sequence(&[
                &der::object_id(oid::EC_PUBLIC_KEY),
                &der::object_id(curve_oid(*curve)),
            ]),
            PublicKey::Ed25519(_) => der::sequence(&[&der::object_id(oid::ED25519)]),
        };
        der::sequence(&[&alg, &der::bits(&self.key_bytes())])
    }

    /// The bytes of the `subjectPublicKey` BIT STRING (what key identifiers hash).
    #[must_use]
    pub fn key_bytes(&self) -> Vec<u8> {
        match self {
            PublicKey::Rsa(k) | PublicKey::RsaPss { key: k, .. } => der::sequence(&[
                &der::unsigned_integer(&k.modulus()),
                &der::unsigned_integer(&k.exponent()),
            ]),
            PublicKey::Ec { point, .. } => point.clone(),
            PublicKey::Ed25519(k) => k.to_vec(),
        }
    }

    /// Verifies `sig` over `msg`. ECDSA signatures are DER `Ecdsa-Sig-Value`s, as in X.509.
    ///
    /// # Errors
    ///
    /// [`Error::BadSignature`] when the signature does not verify, and [`Error::InvalidKey`] when `alg`
    /// does not fit this key.
    pub fn verify(&self, alg: SignatureAlgorithm, msg: &[u8], sig: &[u8]) -> Result<(), Error> {
        let ok = match (self, alg) {
            (PublicKey::Rsa(k), SignatureAlgorithm::RsaPkcs1(h)) => k.verify_pkcs1v15(h, msg, sig),
            (PublicKey::Rsa(k), SignatureAlgorithm::RsaPss { hash, salt_len }) => {
                k.verify_pss(hash, msg, salt_len, sig)
            }
            (PublicKey::RsaPss { key, limits }, SignatureAlgorithm::RsaPss { hash, salt_len })
                if limits.is_none_or(|(h, shortest)| h == hash && salt_len >= shortest) =>
            {
                key.verify_pss(hash, msg, salt_len, sig)
            }
            (PublicKey::Ec { curve, point }, SignatureAlgorithm::Ecdsa(h)) => {
                ec::ecdsa_sig_from_der(*curve, sig)
                    .is_some_and(|raw| ec::ecdsa_verify(*curve, point, h, msg, &raw))
            }
            (PublicKey::Ed25519(k), SignatureAlgorithm::Ed25519) => ed25519_verify(k, msg, sig),
            _ => return Err(Error::InvalidKey),
        };
        if ok { Ok(()) } else { Err(Error::BadSignature) }
    }
}

impl PartialEq for PublicKey {
    fn eq(&self, other: &PublicKey) -> bool {
        self.to_spki() == other.to_spki()
    }
}

impl Eq for PublicKey {}

/// Secret bytes wiped when dropped.
#[derive(Clone)]
struct Secret(Vec<u8>);

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&self.0);
    }
}

/// A private key.
#[derive(Clone)]
pub enum PrivateKey {
    /// RSA, with its PKCS #1 `RSAPrivateKey` encoding kept to write it back.
    Rsa(RsaPrivateKey, SecretDer),
    /// ECDSA on a NIST curve.
    Ec(EcPrivateKey),
    /// Ed25519, with its seed.
    Ed25519(Ed25519KeyPair, SecretDer),
}

/// Private key material that is wiped when dropped.
#[derive(Clone)]
pub struct SecretDer(Secret);

impl std::fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrivateKey::Rsa(..) => f.write_str("PrivateKey(RSA)"),
            PrivateKey::Ec(k) => write!(f, "PrivateKey({:?})", k.curve()),
            PrivateKey::Ed25519(..) => f.write_str("PrivateKey(Ed25519)"),
        }
    }
}

fn parse_pkcs1(data: &[u8]) -> Result<PrivateKey, Error> {
    let mut fields = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    if der::small_unsigned(fields.read(tag::INTEGER)?)? != 0 {
        return Err(Error::UnsupportedAlgorithm);
    }
    let modulus = der::unsigned(fields.read(tag::INTEGER)?)?;
    let public = der::unsigned(fields.read(tag::INTEGER)?)?;
    let private = der::unsigned(fields.read(tag::INTEGER)?)?;
    let prime1 = der::unsigned(fields.read(tag::INTEGER)?)?;
    let prime2 = der::unsigned(fields.read(tag::INTEGER)?)?;
    // The exponents and the coefficient of the Chinese remainder theorem follow from the values above.
    for _ in 0..3 {
        der::unsigned(fields.read(tag::INTEGER)?)?;
    }
    fields.finish()?;
    let key = RsaPrivateKey::with_primes(modulus, public, private, prime1, prime2)
        .map_err(|_| Error::InvalidKey)?;
    Ok(PrivateKey::Rsa(key, SecretDer(Secret(data.to_vec()))))
}

fn parse_sec1(data: &[u8], curve: Option<NamedCurve>) -> Result<PrivateKey, Error> {
    let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
    if der::small_unsigned(r.read(tag::INTEGER)?)? != 1 {
        return Err(Error::Der);
    }
    let d = r.read(tag::OCTET_STRING)?;
    let inner = match r.read_optional(tag::context(0))? {
        Some(v) => Some(curve_from_oid(der::oid(der::read_single(v, tag::OID)?.value)?)?),
        None => None,
    };
    let public = r.read_optional(tag::context(1))?;
    r.finish()?;
    let curve = match (curve, inner) {
        (Some(a), Some(b)) if a != b => return Err(Error::InvalidKey),
        (Some(c), _) | (None, Some(c)) => c,
        (None, None) => return Err(Error::Der),
    };
    let key = EcPrivateKey::from_bytes(curve, d).map_err(|_| Error::InvalidKey)?;
    if let Some(p) = public {
        let bits = der::octet_aligned_bits(der::read_single(p, tag::BIT_STRING)?.value)?;
        if bits != key.public_key().as_slice() {
            return Err(Error::InvalidKey);
        }
    }
    Ok(PrivateKey::Ec(key))
}

fn ed25519_from_seed(seed: &[u8]) -> Result<PrivateKey, Error> {
    let seed: [u8; 32] = seed.try_into().map_err(|_| Error::InvalidKey)?;
    Ok(PrivateKey::Ed25519(Ed25519KeyPair::from_seed(&seed), SecretDer(Secret(seed.to_vec()))))
}

/// PBES2 parameters of an encrypted PKCS #8 key.
#[derive(Clone, Copy, Debug)]
pub struct Pbes2Params<'a> {
    /// PBKDF2 salt.
    pub salt: &'a [u8],
    /// PBKDF2 iterations.
    pub iterations: u32,
    /// AES-CBC initialization vector.
    pub iv: [u8; 16],
}

fn derive_pbkdf2(
    prf: HashAlgorithm,
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    out: &mut [u8],
) {
    match prf {
        HashAlgorithm::Sha1 => pbkdf2::<Sha1>(password, salt, iterations, out),
        HashAlgorithm::Sha384 => pbkdf2::<Sha384>(password, salt, iterations, out),
        HashAlgorithm::Sha512 => pbkdf2::<Sha512>(password, salt, iterations, out),
        HashAlgorithm::Sha224 | HashAlgorithm::Sha256 => {
            pbkdf2::<Sha256>(password, salt, iterations, out);
        }
    }
}

/// Decrypts `data` with the PBES2 `AlgorithmIdentifier` `alg` (DER): PBKDF2 with HMAC-SHA-1, -256, -384 or -512 and
/// AES-CBC, as an encrypted PKCS #8 key or a PKCS #12 bag uses it.
///
/// # Errors
///
/// [`Error::Decrypt`] when the password or the padding is wrong, [`Error::UnsupportedAlgorithm`] for another scheme or
/// more than [`MAX_PBKDF2_ITERATIONS`], and [`Error::Der`] for malformed parameters.
pub fn pbes2_decrypt(alg: &[u8], data: &[u8], password: &[u8]) -> Result<Vec<u8>, Error> {
    decrypt_pbes2(der::read_single(alg, tag::SEQUENCE)?.value, data, password)
}

/// Encrypts `plain` with PBES2, PBKDF2 with HMAC-SHA-256 and AES-256-CBC: the DER `AlgorithmIdentifier` and the
/// ciphertext.
///
/// # Errors
///
/// [`Error::UnsupportedAlgorithm`] for 0 iterations or more than [`MAX_PBKDF2_ITERATIONS`].
pub fn pbes2_encrypt(
    plain: &[u8],
    password: &[u8],
    params: Pbes2Params<'_>,
) -> Result<(Vec<u8>, Vec<u8>), Error> {
    if params.iterations == 0 || u64::from(params.iterations) > MAX_PBKDF2_ITERATIONS {
        return Err(Error::UnsupportedAlgorithm);
    }
    let mut key = Secret(vec![0u8; 32]);
    pbkdf2::<Sha256>(password, params.salt, params.iterations, &mut key.0);
    let aes = Aes::new(&key.0).map_err(|_| Error::InvalidKey)?;
    let enc = modes::cbc_encrypt(&aes, &params.iv, plain);
    let kdf = der::sequence(&[
        &der::object_id(oid::PBKDF2),
        &der::sequence(&[
            &der::octets(params.salt),
            &der::small_integer(u64::from(params.iterations)),
            &der::sequence(&[&der::object_id(oid::HMAC_SHA256), &der::null()]),
        ]),
    ]);
    let scheme = der::sequence(&[&der::object_id(oid::AES256_CBC), &der::octets(&params.iv)]);
    let alg = der::sequence(&[&der::object_id(oid::PBES2), &der::sequence(&[&kdf, &scheme])]);
    Ok((alg, enc))
}

fn decrypt_pbes2(alg: &[u8], data: &[u8], password: &[u8]) -> Result<Vec<u8>, Error> {
    let mut scheme = der::Reader::new(alg);
    if der::oid(scheme.read(tag::OID)?)? != oid::PBES2 {
        return Err(Error::UnsupportedAlgorithm);
    }
    let params = scheme.read(tag::SEQUENCE)?;
    scheme.finish()?;
    let mut pbes2 = der::Reader::new(params);
    let kdf = pbes2.read(tag::SEQUENCE)?;
    let enc = pbes2.read(tag::SEQUENCE)?;
    pbes2.finish()?;
    let mut kdf_info = der::Reader::new(kdf);
    if der::oid(kdf_info.read(tag::OID)?)? != oid::PBKDF2 {
        return Err(Error::UnsupportedAlgorithm);
    }
    let mut kp = der::Reader::new(kdf_info.read(tag::SEQUENCE)?);
    kdf_info.finish()?;
    let salt = kp.read(tag::OCTET_STRING)?;
    let iterations = der::small_unsigned(kp.read(tag::INTEGER)?)?;
    let key_len = kp.read_optional(tag::INTEGER)?.map(der::small_unsigned).transpose()?;
    let prf = match kp.read_optional(tag::SEQUENCE)? {
        None => HashAlgorithm::Sha1,
        Some(v) => {
            let mut pr = der::Reader::new(v);
            let hash = match der::oid(pr.read(tag::OID)?)? {
                oid::HMAC_SHA1 => HashAlgorithm::Sha1,
                oid::HMAC_SHA256 => HashAlgorithm::Sha256,
                oid::HMAC_SHA384 => HashAlgorithm::Sha384,
                oid::HMAC_SHA512 => HashAlgorithm::Sha512,
                _ => return Err(Error::UnsupportedAlgorithm),
            };
            null_or_absent(&mut pr)?;
            hash
        }
    };
    kp.finish()?;
    let mut e = der::Reader::new(enc);
    let aes_len = match der::oid(e.read(tag::OID)?)? {
        oid::AES128_CBC => 16,
        oid::AES192_CBC => 24,
        oid::AES256_CBC => 32,
        _ => return Err(Error::UnsupportedAlgorithm),
    };
    let iv: [u8; 16] = e.read(tag::OCTET_STRING)?.try_into().map_err(|_| Error::Der)?;
    e.finish()?;
    if iterations == 0
        || iterations > MAX_PBKDF2_ITERATIONS
        || key_len.is_some_and(|l| l != aes_len as u64)
    {
        return Err(Error::UnsupportedAlgorithm);
    }
    let mut key = Secret(vec![0u8; aes_len]);
    let iterations = u32::try_from(iterations).map_err(|_| Error::UnsupportedAlgorithm)?;
    derive_pbkdf2(prf, password, salt, iterations, &mut key.0);
    let aes = Aes::new(&key.0).map_err(|_| Error::Decrypt)?;
    modes::cbc_decrypt(&aes, &iv, data).map_err(|_| Error::Decrypt)
}

impl PrivateKey {
    /// Generates an ECDSA key from at least `scalar_len + 8` random bytes.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when `random` is shorter than the scalar plus 8 bytes or longer than twice
    /// the scalar.
    pub fn generate_ec(curve: NamedCurve, random: &[u8]) -> Result<PrivateKey, Error> {
        EcPrivateKey::from_random(curve, random).map(PrivateKey::Ec).map_err(|_| Error::InvalidKey)
    }

    /// An Ed25519 key from its 32-byte seed.
    #[must_use]
    pub fn ed25519(seed: &[u8; 32]) -> PrivateKey {
        PrivateKey::Ed25519(Ed25519KeyPair::from_seed(seed), SecretDer(Secret(seed.to_vec())))
    }

    /// Parses a DER PKCS #8 `PrivateKeyInfo` or `OneAsymmetricKey`.
    ///
    /// # Errors
    ///
    /// [`Error::Der`] for a malformed key, [`Error::UnsupportedAlgorithm`] for an unknown key type or
    /// curve, and [`Error::InvalidKey`] for a key that is not valid for its algorithm.
    pub fn from_pkcs8(data: &[u8]) -> Result<PrivateKey, Error> {
        let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
        if der::small_unsigned(r.read(tag::INTEGER)?)? > 1 {
            return Err(Error::Der);
        }
        let alg = r.read(tag::SEQUENCE)?;
        let key = r.read(tag::OCTET_STRING)?;
        r.read_optional(tag::context(0))?;
        r.read_optional(tag::context_primitive(1))?;
        r.finish()?;
        let mut a = der::Reader::new(alg);
        match der::oid(a.read(tag::OID)?)? {
            oid::RSA_ENCRYPTION => {
                null_or_absent(&mut a)?;
                parse_pkcs1(key)
            }
            oid::EC_PUBLIC_KEY => {
                let curve = curve_from_oid(der::oid(a.read(tag::OID)?)?)?;
                a.finish()?;
                parse_sec1(key, Some(curve))
            }
            oid::ED25519 => {
                a.finish()?;
                ed25519_from_seed(der::read_single(key, tag::OCTET_STRING)?.value)
            }
            _ => Err(Error::UnsupportedAlgorithm),
        }
    }

    /// Parses a DER SEC 1 `ECPrivateKey` that names its curve.
    ///
    /// # Errors
    ///
    /// As [`Self::from_pkcs8`].
    pub fn from_sec1(data: &[u8]) -> Result<PrivateKey, Error> {
        parse_sec1(data, None)
    }

    /// Parses a DER PKCS #1 `RSAPrivateKey`.
    ///
    /// # Errors
    ///
    /// As [`Self::from_pkcs8`].
    pub fn from_pkcs1(data: &[u8]) -> Result<PrivateKey, Error> {
        parse_pkcs1(data)
    }

    /// Decrypts a DER PKCS #8 `EncryptedPrivateKeyInfo` (PBES2 with PBKDF2 and AES-CBC).
    ///
    /// # Errors
    ///
    /// [`Error::Decrypt`] when the password or the padding is wrong, [`Error::UnsupportedAlgorithm`]
    /// for an unknown encryption scheme, and the errors of [`Self::from_pkcs8`].
    pub fn from_encrypted_pkcs8(data: &[u8], password: &[u8]) -> Result<PrivateKey, Error> {
        let mut r = der::Reader::new(der::read_single(data, tag::SEQUENCE)?.value);
        let alg = r.read(tag::SEQUENCE)?;
        let enc = r.read(tag::OCTET_STRING)?;
        r.finish()?;
        let plain = Secret(decrypt_pbes2(alg, enc, password)?);
        PrivateKey::from_pkcs8(&plain.0).map_err(|_| Error::Decrypt)
    }

    /// The first private key of a PEM file: `PRIVATE KEY`, `EC PRIVATE KEY`, `RSA PRIVATE KEY`
    /// or, with a password, `ENCRYPTED PRIVATE KEY`.
    ///
    /// # Errors
    ///
    /// [`Error::Pem`] for malformed PEM or an unexpected label, [`Error::Decrypt`] when an encrypted key has no
    /// password or the wrong one, and the errors of [`Self::from_pkcs8`].
    pub fn from_pem(text: &str, password: Option<&[u8]>) -> Result<PrivateKey, Error> {
        for block in pem::parse_all(text)? {
            if !block.headers.is_empty() {
                return legacy::decrypt(&block, password);
            }
            match (block.label.as_str(), password) {
                (pem::label::PRIVATE_KEY, _) => return PrivateKey::from_pkcs8(&block.der),
                (pem::label::EC_PRIVATE_KEY, _) => return PrivateKey::from_sec1(&block.der),
                (pem::label::RSA_PRIVATE_KEY, _) => return PrivateKey::from_pkcs1(&block.der),
                (pem::label::ENCRYPTED_PRIVATE_KEY, Some(p)) => {
                    return PrivateKey::from_encrypted_pkcs8(&block.der, p);
                }
                (pem::label::ENCRYPTED_PRIVATE_KEY, None) => return Err(Error::Decrypt),
                _ => {}
            }
        }
        Err(Error::Pem)
    }

    /// The DER PKCS #8 `PrivateKeyInfo`.
    #[must_use]
    pub fn to_pkcs8(&self) -> Vec<u8> {
        let (alg, key) = match self {
            PrivateKey::Rsa(_, der_key) => (
                der::sequence(&[&der::object_id(oid::RSA_ENCRYPTION), &der::null()]),
                der_key.0.0.clone(),
            ),
            PrivateKey::Ec(k) => (
                der::sequence(&[
                    &der::object_id(oid::EC_PUBLIC_KEY),
                    &der::object_id(curve_oid(k.curve())),
                ]),
                der::sequence(&[
                    &der::small_integer(1),
                    &der::octets(&k.to_bytes()),
                    &der::tlv(tag::context(1), &der::bits(&k.public_key())),
                ]),
            ),
            PrivateKey::Ed25519(_, seed) => {
                (der::sequence(&[&der::object_id(oid::ED25519)]), der::octets(&seed.0.0))
            }
        };
        let key = Secret(key);
        der::sequence(&[&der::small_integer(0), &alg, &der::octets(&key.0)])
    }

    /// The DER `EncryptedPrivateKeyInfo` with PBES2, PBKDF2 with HMAC-SHA-256 and AES-256-CBC.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedAlgorithm`] when this key has no PKCS #8 form.
    pub fn to_encrypted_pkcs8(
        &self,
        password: &[u8],
        params: Pbes2Params<'_>,
    ) -> Result<Vec<u8>, Error> {
        let plain = Secret(self.to_pkcs8());
        let (alg, enc) = pbes2_encrypt(&plain.0, password, params)?;
        Ok(der::sequence(&[&alg, &der::octets(&enc)]))
    }

    /// The public key.
    #[must_use]
    pub fn public_key(&self) -> PublicKey {
        match self {
            PrivateKey::Rsa(k, _) => PublicKey::Rsa(k.public_key().clone()),
            PrivateKey::Ec(k) => PublicKey::Ec { curve: k.curve(), point: k.public_key() },
            PrivateKey::Ed25519(k, _) => PublicKey::Ed25519(k.public_key()),
        }
    }

    /// The algorithm `sign` uses: PKCS #1 v1.5 with SHA-256 for RSA, ECDSA with the curve's hash,
    /// Ed25519.
    #[must_use]
    pub fn default_algorithm(&self) -> SignatureAlgorithm {
        match self {
            PrivateKey::Rsa(..) => SignatureAlgorithm::RsaPkcs1(HashAlgorithm::Sha256),
            PrivateKey::Ec(k) => SignatureAlgorithm::Ecdsa(k.curve().hash()),
            PrivateKey::Ed25519(..) => SignatureAlgorithm::Ed25519,
        }
    }

    /// Signs `msg` with the default algorithm; ECDSA signatures come out as DER.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when an RSA key's modulus is too small for the PKCS #1 v1.5 encoding of a
    /// SHA-256 digest.
    pub fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, Error> {
        match self {
            PrivateKey::Rsa(k, _) => {
                k.sign_pkcs1v15(HashAlgorithm::Sha256, msg).map_err(|_| Error::InvalidKey)
            }
            PrivateKey::Ec(k) => Ok(ec::ecdsa_sig_to_der(&k.sign(msg))),
            PrivateKey::Ed25519(k, _) => Ok(k.sign(msg).to_vec()),
        }
    }
}
