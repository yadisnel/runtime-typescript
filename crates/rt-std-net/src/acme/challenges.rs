//! The proofs that this server answers for a domain: `http-01` (RFC 8555, section 8.3) and `tls-alpn-01` (RFC 8737).

use rt_crypto::sha256;
use rt_std_crypto::random::Pool;
use rt_x509::ext::{Extension, GeneralName};
use rt_x509::generate::{CertificateParams, self_signed};
use rt_x509::{Certificate, Name, PrivateKey, der};

use super::Error;
use super::jose::new_key;

/// The protocol of ALPN that asks for the certificate of a proof.
pub const ALPN: &[u8] = b"acme-tls/1";
/// The route of the proofs of `http-01`.
pub const ROUTE: &str = "/.well-known/acme-challenge/";
/// `id-pe-acmeIdentifier`, 1.3.6.1.5.5.7.1.31.
const IDENTIFIER: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x1f];
/// How long the certificate of a proof is valid before and after it is made, in seconds.
const MARGIN: i64 = 86_400;

/// A way to prove it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The certificate of [`Proof::certificate`] on port 443.
    TlsAlpn01,
    /// The text of [`answer`] on port 80.
    Http01,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::TlsAlpn01 => "tls-alpn-01",
            Kind::Http01 => "http-01",
        }
    }
}

/// What the authority looks for in the server of a domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    /// Where it looks.
    pub kind: Kind,
    /// The domain.
    pub domain: String,
    /// The name of the proof, of base64url characters.
    pub token: String,
    /// The proof.
    pub authorization: String,
}

/// The proofs as the text of a record, which other processes read.
pub(super) fn to_text(proofs: &[Proof]) -> String {
    let line = |proof: &Proof| {
        let Proof { kind, domain, token, authorization } = proof;
        format!("{} {domain} {token} {authorization}\n", kind.name())
    };
    proofs.iter().map(line).collect::<Vec<_>>().concat()
}

/// The proofs of the text of [`to_text`]. A line of another form has none.
pub(super) fn from_text(text: &str) -> Vec<Proof> {
    let proof = |line: &str| {
        let [kind, domain, token, authorization] = line.split(' ').collect::<Vec<_>>().try_into().ok()?;
        let kind = [Kind::TlsAlpn01, Kind::Http01].into_iter().find(|known| known.name() == kind)?;
        let [domain, token, authorization] = [domain, token, authorization].map(str::to_owned);
        Some(Proof { kind, domain, token, authorization })
    };
    text.lines().filter_map(proof).collect()
}

/// The body of the response to `path`, a route under [`ROUTE`].
#[must_use]
pub fn answer<'a>(path: &str, proofs: &'a [Proof]) -> Option<&'a str> {
    let token = path.strip_prefix(ROUTE)?;
    let found = proofs.iter().find(|proof| proof.kind == Kind::Http01 && proof.token == token)?;
    Some(&found.authorization)
}

impl Proof {
    /// The certificate for the connections with [`ALPN`] and the domain, and its key. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] when the system gives no random bytes.
    pub fn certificate(&self, now: i64, random: &mut Pool) -> Result<(Certificate, PrivateKey), Error> {
        let key = new_key(random)?;
        let serial = random.array().map_err(|_| Error::Key)?;
        let mut params = CertificateParams::node(serial, Name::build(&[]), now - MARGIN, now + MARGIN);
        params.alt_names = vec![GeneralName::Dns(self.domain.clone())];
        let digest = sha256(self.authorization.as_bytes());
        params.extra = vec![Extension { oid: IDENTIFIER.to_vec(), critical: true, value: der::octets(&digest) }];
        let certificate = self_signed(&params, &key).map_err(|_| Error::Key)?;
        Ok((certificate, key))
    }
}
