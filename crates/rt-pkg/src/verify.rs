//! The signatures of a registry (061 FR-010, FR-011). The registry signs each version with an Ed25519 key, and `rt.lock`
//! has the identifier of that key, which is a hash of it: another key cannot take its place.

use rt_crypto::curve25519::ed25519_verify;
use rt_encoding_core::from_base64;
use rt_json_core::{Value, parse};

use crate::archive::{CHECKSUM, checksum};

/// The first line of what a registry signs, with the version of the format.
const FORMAT: &str = "rt-registry-v1";
/// The first line of what it signs of the compiled code of a version.
const COMPILED: &str = "rt-registry-ir-v1";
/// What the identifier of a key starts with.
const SIGNER: &str = "ed25519:";
/// The hexadecimal digits of the identifier of a key.
const DIGITS: usize = 32;
/// The shape of an instant; instants with it are in the order of their texts.
const INSTANT: &[u8] = b"0000-00-00T00:00:00Z";

/// Whether the registry checked where a version was built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// A workflow with an identity built it from a commit that is known.
    Verified,
    /// Somebody published it from their machine.
    Unverified,
}

impl Provenance {
    /// Its name in the answers of a registry and in what it signs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified => "unverified",
        }
    }

    /// The one of a name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Verified, Self::Unverified].into_iter().find(|one| one.name() == name)
    }
}

/// What a registry says of a version with its signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seal {
    /// The identifier of the key.
    pub signer: String,
    signature: Vec<u8>,
    published: String,
    /// Whether where it was built is known.
    pub provenance: Provenance,
}

/// A key of a registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    id: String,
    bytes: Vec<u8>,
    from: String,
    until: Option<String>,
}

/// The identifier of a public key.
#[must_use]
pub fn signer(key: &[u8]) -> String {
    format!("{SIGNER}{}", &checksum(key)[CHECKSUM.len()..][..DIGITS])
}

/// Whether a text is the identifier of a key.
#[must_use]
pub fn is_signer(text: &str) -> bool {
    let digits = text.strip_prefix(SIGNER).unwrap_or_default();
    digits.len() == DIGITS && digits.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What a registry signs of a version.
#[must_use]
pub fn signed_text(name: &str, version: &str, checksum: &str, published: &str, provenance: Provenance) -> String {
    [FORMAT, name, version, checksum, published, provenance.name(), ""].join("\n")
}

/// The compiled code of a version of a package: what a registry signs of it.
#[derive(Clone, Copy, Debug)]
pub struct Compiled<'a> {
    /// The name of the package.
    pub name: &'a str,
    /// Its version.
    pub version: &'a str,
    /// The checksum of the archive with its source.
    pub source: &'a str,
    /// The target of the code.
    pub target: &'a str,
    /// The version of rt that compiled it.
    pub toolchain: &'a str,
}

impl Compiled<'_> {
    /// What the registry signs: `checksum` is that of the archive with the code, and `built` when it was compiled.
    #[must_use]
    pub fn signed_text(&self, checksum: &str, built: &str) -> String {
        let Self { name, version, source, target, toolchain } = self;
        [COMPILED, name, version, source, target, toolchain, checksum, built, ""].join("\n")
    }

    /// Checks the signature of the code, as the field of the answer has it: the identifier of the key, the instant and
    /// the signature in base64, with spaces between them.
    ///
    /// # Errors
    ///
    /// Why it is not of the registry.
    pub fn verify(&self, keys: &[Key], checksum: &str, field: &str) -> Result<(), String> {
        let parts: Vec<&str> = field.split(' ').collect();
        let [signer, built, signature] = parts[..] else { return Err("the signature is not in its form".to_owned()) };
        let signature = from_base64(signature).filter(|_| is_signer(signer) && is_instant(built));
        let signature = signature.ok_or("the signature is not in its form")?;
        signed(keys, (signer, built), &self.signed_text(checksum, built), &signature)
    }
}

/// Whether a text is an instant as the registry writes it.
fn is_instant(text: &str) -> bool {
    let is_right = |(given, form): (u8, &u8)| if *form == b'0' { given.is_ascii_digit() } else { given == *form };
    text.len() == INSTANT.len() && text.bytes().zip(INSTANT).all(is_right)
}

fn instant(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().filter(|text| is_instant(text)).map(str::to_owned)
}

/// The signature of a version in the answer of a registry; none when it has something wrong.
#[must_use]
pub fn seal(version: &Value) -> Option<Seal> {
    let signature = version.get("signature")?;
    Some(Seal {
        signer: signature.get("key")?.as_str().filter(|id| is_signer(id))?.to_owned(),
        signature: from_base64(signature.get("value")?.as_str()?)?,
        published: instant(version, "published")?,
        provenance: Provenance::from_name(version.get("provenance")?.as_str()?)?,
    })
}

fn key(value: &Value) -> Option<Key> {
    let bytes = from_base64(value.get("key")?.as_str()?).filter(|bytes| bytes.len() == 32)?;
    let until = match value.get("until") {
        None | Some(Value::Null) => None,
        Some(_) => Some(instant(value, "until")?),
    };
    Some(Key { id: signer(&bytes), bytes, from: instant(value, "from")?, until })
}

/// The keys in the answer of a registry; none when it has something wrong.
#[must_use]
pub fn keys(bytes: &[u8]) -> Option<Vec<Key>> {
    parse(bytes).ok()?.get("keys")?.as_array()?.iter().map(key).collect()
}

/// Checks the signature of a version.
///
/// # Errors
///
/// Why it is not of the registry.
pub fn verify(keys: &[Key], name: &str, version: &str, checksum: &str, seal: &Seal) -> Result<(), String> {
    let text = signed_text(name, version, checksum, &seal.published, seal.provenance);
    signed(keys, (&seal.signer, &seal.published), &text, &seal.signature)
}

/// Checks that the key `signer` signed a text at an instant when it was in use.
fn signed(keys: &[Key], (signer, at): (&str, &str), text: &str, signature: &[u8]) -> Result<(), String> {
    let Some(key) = keys.iter().find(|key| key.id == signer) else {
        return Err(format!("the registry does not publish the key `{signer}`"));
    };
    let is_in_time = *key.from <= *at && key.until.as_ref().is_none_or(|until| *at <= **until);
    if !is_in_time {
        return Err(format!("the key `{signer}` was not in use on {at}"));
    }
    let is_right = ed25519_verify(&key.bytes, text.as_bytes(), signature);
    if is_right { Ok(()) } else { Err(format!("the signature is not of the key `{signer}`")) }
}

#[cfg(test)]
mod tests {
    use rt_crypto::curve25519::Ed25519KeyPair;
    use rt_encoding_core::base64;

    use super::*;

    const DAY: &str = "2026-12-29T10:00:00Z";

    fn published(pair: &Ed25519KeyPair, until: &str) -> Vec<Key> {
        let key = base64(&pair.public_key());
        let text = format!("{{\"keys\":[{{\"key\":\"{key}\",\"from\":\"2026-01-01T00:00:00Z\"{until}}}]}}");
        keys(text.as_bytes()).expect("the keys")
    }

    fn sealed(pair: &Ed25519KeyPair, signed: &str) -> Seal {
        let (id, value) = (signer(&pair.public_key()), base64(&pair.sign(signed.as_bytes())));
        let text = format!(
            "{{\"published\":\"{DAY}\",\"provenance\":\"verified\",\"signature\":{{\"key\":\"{id}\",\"value\":\"{value}\"}}}}"
        );
        seal(&parse(text.as_bytes()).expect("JSON")).expect("a signature")
    }

    #[test]
    fn a_signature_is_of_a_version_with_its_checksum_and_its_provenance() {
        let pair = Ed25519KeyPair::from_seed(&[7; 32]);
        let text = signed_text("@a/dates", "1.0.0", "sha256:00", DAY, Provenance::Verified);
        assert_eq!(text, format!("rt-registry-v1\n@a/dates\n1.0.0\nsha256:00\n{DAY}\nverified\n"));
        let (keys, seal) = (published(&pair, ""), sealed(&pair, &text));
        assert_eq!(verify(&keys, "@a/dates", "1.0.0", "sha256:00", &seal), Ok(()));
        for (name, version, sum) in
            [("@b/dates", "1.0.0", "sha256:00"), ("@a/dates", "1.0.1", "sha256:00"), ("@a/dates", "1.0.0", "sha256:01")]
        {
            assert!(verify(&keys, name, version, sum, &seal).is_err_and(|why| why.contains("is not of the key")));
        }
        let other = Seal { provenance: Provenance::Unverified, ..seal };
        assert!(verify(&keys, "@a/dates", "1.0.0", "sha256:00", &other).is_err());
    }

    #[test]
    fn the_signature_of_compiled_code_covers_where_it_comes_from() {
        let code = Compiled {
            name: "@a/dates",
            version: "1.0.0",
            source: "sha256:00",
            target: "linux-x64",
            toolchain: "1.0.0",
        };
        // The text of `registry/tests/seal.test.ts`.
        let text = format!("rt-registry-ir-v1\n@a/dates\n1.0.0\nsha256:00\nlinux-x64\n1.0.0\nsha256:01\n{DAY}\n");
        assert_eq!(code.signed_text("sha256:01", DAY), text);
    }

    #[test]
    fn a_key_signs_while_it_is_in_use() {
        let pair = Ed25519KeyPair::from_seed(&[7; 32]);
        let seal = sealed(&pair, &signed_text("a", "1.0.0", "sha256:00", DAY, Provenance::Verified));
        let check = |keys: &[Key]| verify(keys, "a", "1.0.0", "sha256:00", &seal);
        assert_eq!(check(&published(&pair, ",\"until\":\"2027-01-01T00:00:00Z\"")), Ok(()));
        let late = check(&published(&pair, ",\"until\":\"2026-12-01T00:00:00Z\"")).expect_err("too late");
        assert!(late.contains("was not in use on 2026-12-29T10:00:00Z"), "{late}");
        let unknown = check(&published(&Ed25519KeyPair::from_seed(&[8; 32]), "")).expect_err("another key");
        assert!(unknown.contains("does not publish the key `ed25519:"), "{unknown}");
    }

    #[test]
    fn what_is_no_key_and_no_signature_is_refused() {
        for text in ["", "{}", r#"{"keys":[{}]}"#, r#"{"keys":[{"key":"AAAA","from":"2026-01-01T00:00:00Z"}]}"#] {
            assert_eq!(keys(text.as_bytes()), None, "{text}");
        }
        assert!(is_signer("ed25519:0123456789abcdef0123456789abcdef"));
        assert!(!is_signer("ed25519:0123") && !is_signer("rsa:0123456789abcdef0123456789abcdef"));
        let text = r#"{"published":"yesterday","provenance":"verified","signature":{"key":"k","value":""}}"#;
        assert_eq!(seal(&parse(text.as_bytes()).expect("JSON")), None);
    }
}
