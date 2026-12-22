//! The signatures of the requests (RFC 7515) with ES256, and the key as a JWK (RFC 7517).

use rt_crypto::{HashAlgorithm, sha256};
use rt_json_core::{Object, Value, to_string};
use rt_std_crypto::random::Pool;
use rt_std_encoding::base64;
use rt_x509::pem::{encode, label};
use rt_x509::{PrivateKey, PublicKey};

use super::Error;

/// Unpadded base64url.
pub fn base64url(bytes: &[u8]) -> String {
    base64::encode(bytes, true, false).into_iter().map(char::from).collect()
}

/// An object with `fields`, in their order.
pub fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let mut object = Object::new();
    for (name, value) in fields {
        object.insert(name, value);
    }
    object.into()
}

fn text(value: &Value) -> Result<String, Error> {
    to_string(value).map_err(|_| Error::Response("has a number that JSON does not have"))
}

/// How a request says whose it is.
#[derive(Clone, Copy)]
pub enum Identity<'a> {
    /// The key itself, before there is an account.
    Key,
    /// The URL of the account.
    Account(&'a str),
}

/// The key of an account, of ECDSA with P-256.
#[derive(Clone, Debug)]
pub struct AccountKey {
    key: PrivateKey,
    x: String,
    y: String,
}

impl AccountKey {
    /// The account of `key`.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] for a key that is not of P-256.
    pub fn new(key: PrivateKey) -> Result<Self, Error> {
        // The point is 04, x and y.
        let point = match key.public_key() {
            PublicKey::Ec { point, .. } if point.len() == 65 => point,
            _ => return Err(Error::Key),
        };
        Ok(Self { key, x: base64url(&point[1..33]), y: base64url(&point[33..]) })
    }

    /// The account whose key is in `pem`.
    ///
    /// # Errors
    ///
    /// As [`AccountKey::new`].
    pub fn from_pem(pem: &str) -> Result<Self, Error> {
        Self::new(PrivateKey::from_pem(pem, None).map_err(|_| Error::Key)?)
    }

    /// The key in PEM, for the store.
    #[must_use]
    pub fn to_pem(&self) -> rt_std_crypto::Secret {
        let der = rt_std_crypto::Secret::from(self.key.to_pkcs8());
        encode(label::PRIVATE_KEY, &der).into_bytes().into()
    }

    /// A new account.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] when the system gives no random bytes.
    pub fn generate(random: &mut Pool) -> Result<Self, Error> {
        Self::new(new_key(random)?)
    }

    /// The public key, with its names in the order that RFC 7638 hashes.
    fn jwk(&self) -> Value {
        let (x, y) = (self.x.as_str(), self.y.as_str());
        object([("crv", "P-256".into()), ("kty", "EC".into()), ("x", x.into()), ("y", y.into())])
    }

    /// The thumbprint of the key (RFC 7638).
    fn thumbprint(&self) -> String {
        let jwk = format!(r#"{{"crv":"P-256","kty":"EC","x":"{}","y":"{}"}}"#, self.x, self.y);
        base64url(&sha256(jwk.as_bytes()))
    }

    /// What proves to the authority that the server of a domain knows this key (RFC 8555, section 8.1).
    #[must_use]
    pub fn authorization(&self, token: &str) -> String {
        format!("{token}.{}", self.thumbprint())
    }

    /// The body of a signed request. An empty payload is a request for a document (RFC 8555, section 6.3).
    pub(super) fn sign(&self, who: Identity<'_>, nonce: &str, url: &str, payload: &str) -> Result<String, Error> {
        let PrivateKey::Ec(key) = &self.key else { return Err(Error::Key) };
        let who = match who {
            Identity::Key => ("jwk", self.jwk()),
            Identity::Account(url) => ("kid", url.into()),
        };
        let header = object([("alg", "ES256".into()), ("nonce", nonce.into()), ("url", url.into()), who]);
        text(&signed(&text(&header)?, payload, |input| key.sign(input)))
    }

    /// The account of the customer in the request for a new one (RFC 8555, section 7.3.4).
    pub(super) fn bind(&self, external: &External, url: &str) -> Result<Value, Error> {
        let kid = external.id.as_str();
        let header = object([("alg", "HS256".into()), ("kid", kid.into()), ("url", url.into())]);
        let mac = |input: &[u8]| HashAlgorithm::Sha256.hmac(&external.key, input).as_ref().to_vec();
        Ok(signed(&text(&header)?, &text(&self.jwk())?, mac))
    }
}

/// The flattened form of a signature (RFC 7515, section 7.2.2).
fn signed(header: &str, payload: &str, sign: impl FnOnce(&[u8]) -> Vec<u8>) -> Value {
    let (header, payload) = (base64url(header.as_bytes()), base64url(payload.as_bytes()));
    let signature = base64url(&sign(format!("{header}.{payload}").as_bytes()));
    object([("protected", header.into()), ("payload", payload.into()), ("signature", signature.into())])
}

/// A new key of P-256.
pub fn new_key(random: &mut Pool) -> Result<PrivateKey, Error> {
    let bytes = rt_std_crypto::Secret::from(random.bytes(40).map_err(|_| Error::Key)?);
    PrivateKey::generate_ec(rt_crypto::ec::NamedCurve::P256, &bytes).map_err(|_| Error::Key)
}

/// The account of a customer, for an authority that asks for one.
#[derive(Clone, Debug)]
pub struct External {
    /// The identifier of the key.
    pub id: String,
    /// The key of the HMAC.
    pub key: rt_std_crypto::Secret,
}
