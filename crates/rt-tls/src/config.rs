//! Client and server settings.

use rt_x509::{AnchorLimits, Certificate, Crl, CrlCheck, PrivateKey};

use crate::keyschedule::Secret;
use crate::suites::{CipherSuite, NamedGroup};
use crate::tls12::Tls12Suite;

/// Default lifetime of the session tickets a server issues: one day.
pub const DEFAULT_TICKET_LIFETIME: u32 = 86_400;
/// Longest ticket lifetime TLS 1.3 allows: seven days.
pub const MAX_TICKET_LIFETIME: u32 = 604_800;
/// Longest ticket a server issues and a client keeps, in bytes: with it, the extensions of a `ClientHello` stay
/// under their 65 535 bytes.
pub const MAX_TICKET_LEN: usize = 1 << 15;

/// The lowest protocol version a side accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Version {
    /// TLS 1.2 or 1.3 (for peers that do not have 1.3 yet).
    Tls12,
    /// TLS 1.3 only.
    Tls13,
}

/// A certificate chain, leaf first, with the leaf's private key.
#[derive(Clone, Debug)]
pub struct CertifiedKey {
    /// The chain sent to the peer, leaf first.
    pub chain: Vec<Certificate>,
    /// The leaf's private key.
    pub key: PrivateKey,
    /// The OCSP response of the leaf, which a server staples for a client that asks (`status_request`).
    pub ocsp: Option<Vec<u8>>,
}

impl CertifiedKey {
    /// A chain, leaf first, and the leaf's key, without an OCSP response.
    #[must_use]
    pub fn new(chain: Vec<Certificate>, key: PrivateKey) -> CertifiedKey {
        CertifiedKey { chain, key, ocsp: None }
    }
}

/// What a client does with the OCSP response that a server staples. A client never asks the responder itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OcspPolicy {
    /// Does not ask for a response.
    Off,
    /// Asks. A response that says revoked or does not check fails the handshake. Without a response, or with one
    /// that says unknown, the handshake goes on unless the certificate is must-staple (RFC 7633).
    WhenStapled,
    /// Asks, and every server must staple a response that says good.
    Required,
}

/// How the peer's certificate is validated.
#[derive(Clone, Debug)]
pub struct Trust {
    /// Trust anchors.
    pub anchors: Vec<Certificate>,
    /// Limits of some of the anchors, such as those of `rt_roots::limits`.
    pub limits: Vec<AnchorLimits>,
    /// CRLs to check.
    pub crls: Vec<Crl>,
    /// Which certificates need a CRL.
    pub crl_check: CrlCheck,
    /// SHA-256 of a CA's DER trusted without having it: a certificate of the chain the peer sends
    /// with that hash becomes an anchor, for a peer that knows only the fingerprint of its CA.
    pub pinned: Option<[u8; 32]>,
    /// Whether any certificate is accepted, whatever its path and its names. The peer still proves that it has the key.
    pub is_unchecked: bool,
}

impl Trust {
    /// Trust in `anchors`, without revocation checking.
    #[must_use]
    pub fn anchors(anchors: Vec<Certificate>) -> Trust {
        Trust {
            anchors,
            limits: Vec::new(),
            crls: Vec::new(),
            crl_check: CrlCheck::None,
            pinned: None,
            is_unchecked: false,
        }
    }
}

/// Settings of a client.
#[derive(Clone, Debug)]
pub struct ClientConfig {
    /// How the server's certificate is validated.
    pub trust: Trust,
    /// The client certificate, sent when the server asks for one.
    pub identity: Option<CertifiedKey>,
    /// Suites offered, in order of preference.
    pub suites: Vec<CipherSuite>,
    /// TLS 1.2 suites offered when `min_version` is TLS 1.2, in order of preference.
    pub tls12_suites: Vec<Tls12Suite>,
    /// Whether a TLS 1.2 server must use the extended master secret (RFC 7627; FIPS mode).
    pub require_extended_master_secret: bool,
    /// Groups offered; a key share goes for the first one.
    pub groups: Vec<NamedGroup>,
    /// ALPN protocols offered (empty: no extension).
    pub alpn: Vec<Vec<u8>>,
    /// Lowest version accepted.
    pub min_version: Version,
    /// Highest version offered: TLS 1.2 leaves TLS 1.3 out of the `ClientHello`.
    pub max_version: Version,
    /// What to do with the server's OCSP response.
    pub ocsp: OcspPolicy,
}

impl ClientConfig {
    /// TLS 1.3 with every suite and group, trusting `trust`.
    #[must_use]
    pub fn new(trust: Trust) -> ClientConfig {
        ClientConfig {
            trust,
            identity: None,
            suites: CipherSuite::ALL.to_vec(),
            tls12_suites: Tls12Suite::ALL.to_vec(),
            require_extended_master_secret: false,
            groups: NamedGroup::ALL.to_vec(),
            alpn: Vec::new(),
            min_version: Version::Tls13,
            max_version: Version::Tls13,
            ocsp: OcspPolicy::WhenStapled,
        }
    }

    /// The same settings limited to what FIPS 140-3 approves; TLS
    /// 1.2 also needs the extended master secret (SP 800-135 and FIPS 140-3 IG D.Q).
    #[must_use]
    pub fn fips(self) -> ClientConfig {
        ClientConfig {
            suites: fips_suites(&self.suites),
            tls12_suites: fips_tls12_suites(&self.tls12_suites),
            require_extended_master_secret: true,
            groups: fips_groups(&self.groups),
            ..self
        }
    }
}

/// The AES-GCM suites of `suites`, in their order: ChaCha20-Poly1305 is not FIPS approved.
fn fips_suites(suites: &[CipherSuite]) -> Vec<CipherSuite> {
    suites.iter().copied().filter(|s| s.is_fips_approved()).collect()
}

/// The AES-GCM TLS 1.2 suites of `suites`, in their order.
fn fips_tls12_suites(suites: &[Tls12Suite]) -> Vec<Tls12Suite> {
    suites.iter().copied().filter(|s| s.is_fips_approved()).collect()
}

/// The NIST curves of `groups`, in their order: x25519 is not FIPS approved for key exchange.
fn fips_groups(groups: &[NamedGroup]) -> Vec<NamedGroup> {
    groups.iter().copied().filter(|g| g.is_fips_approved()).collect()
}

/// Whether a server asks for client certificates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClientAuth {
    /// No `CertificateRequest`.
    None,
    /// Asks; a client without a certificate is accepted.
    Optional,
    /// Asks and requires one.
    Required,
}

/// Settings of a server.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// The server's chain and key, for a client that names no host or one no identity of [`Self::sni`] serves.
    pub identity: CertifiedKey,
    /// Other chains and keys, each served to a client whose server name (SNI) is one of its names.
    pub sni: Vec<SniIdentity>,
    /// Chains and keys for the clients that offer one protocol for one name, before any other.
    pub proofs: Vec<ProofIdentity>,
    /// Whether client certificates are requested.
    pub client_auth: ClientAuth,
    /// How client certificates are validated.
    pub trust: Trust,
    /// Suites accepted, in order of preference.
    pub suites: Vec<CipherSuite>,
    /// TLS 1.2 suites accepted when `min_version` is TLS 1.2, in order of preference.
    pub tls12_suites: Vec<Tls12Suite>,
    /// Whether a TLS 1.2 client must offer the extended master secret (RFC 7627; FIPS mode).
    pub require_extended_master_secret: bool,
    /// Groups accepted, in order of preference.
    pub groups: Vec<NamedGroup>,
    /// ALPN protocols, in order of preference (empty: ALPN is ignored).
    pub alpn: Vec<Vec<u8>>,
    /// Key that protects session tickets; `None` issues no tickets and resumes nothing.
    pub ticket_key: Option<Secret>,
    /// Lifetime of issued tickets, seconds (at most seven days).
    pub ticket_lifetime: u32,
    /// Lowest version accepted.
    pub min_version: Version,
    /// Highest version accepted: TLS 1.2 answers every `ClientHello` with TLS 1.2.
    pub max_version: Version,
}

/// A chain and key a server sends to a client that asks for one of its names.
#[derive(Clone, Debug)]
pub struct SniIdentity {
    /// The host names it serves, such as `*.example.com` (a wildcard covers one label).
    pub names: Vec<String>,
    /// Its chain and key.
    pub identity: CertifiedKey,
}

/// A chain and key for a client that offers a protocol of its own for one name: the proofs of RFC 8737. The server asks
/// that client for no certificate.
#[derive(Clone, Debug)]
pub struct ProofIdentity {
    /// The protocol of ALPN.
    pub protocol: Vec<u8>,
    /// The name of the server.
    pub name: String,
    /// The chain and key.
    pub identity: CertifiedKey,
}

/// Whether `pattern` (a host name, or `*.` and a domain) covers the host `name`, ignoring case.
#[must_use]
pub fn name_matches(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_ascii_lowercase(), name.to_ascii_lowercase());
    match pattern.strip_prefix("*.") {
        Some(domain) => {
            name.split_once('.').is_some_and(|(label, rest)| !label.is_empty() && rest == domain)
        }
        None => pattern == name,
    }
}

impl ServerConfig {
    /// The identity for a client that asked for `server_name` with the protocol that was chosen: that of its proof, the
    /// first of [`Self::sni`] with a name that covers it, or [`Self::identity`].
    #[must_use]
    pub fn identity_for(
        &self,
        server_name: Option<&str>,
        protocol: Option<&[u8]>,
    ) -> &CertifiedKey {
        if let Some(proof) = protocol.and_then(|protocol| self.proof_for(server_name, protocol)) {
            return &proof.identity;
        }
        server_name
            .and_then(|name| {
                self.sni.iter().find(|s| s.names.iter().any(|p| name_matches(p, name)))
            })
            .map_or(&self.identity, |s| &s.identity)
    }

    /// The proof of `server_name` for `protocol`.
    pub(crate) fn proof_for(
        &self,
        server_name: Option<&str>,
        protocol: &[u8],
    ) -> Option<&ProofIdentity> {
        let name = server_name?;
        self.proofs.iter().find(|p| p.protocol == protocol && p.name.eq_ignore_ascii_case(name))
    }

    /// TLS 1.3 with every suite and group, no client certificates and no tickets.
    #[must_use]
    pub fn new(identity: CertifiedKey) -> ServerConfig {
        ServerConfig {
            identity,
            sni: Vec::new(),
            proofs: Vec::new(),
            client_auth: ClientAuth::None,
            trust: Trust::anchors(Vec::new()),
            suites: CipherSuite::ALL.to_vec(),
            tls12_suites: Tls12Suite::ALL.to_vec(),
            require_extended_master_secret: false,
            groups: NamedGroup::ALL.to_vec(),
            alpn: Vec::new(),
            ticket_key: None,
            ticket_lifetime: DEFAULT_TICKET_LIFETIME,
            min_version: Version::Tls13,
            max_version: Version::Tls13,
        }
    }

    /// The same settings limited to what FIPS 140-3 approves; TLS
    /// 1.2 also needs the extended master secret (SP 800-135 and FIPS 140-3 IG D.Q).
    #[must_use]
    pub fn fips(self) -> ServerConfig {
        ServerConfig {
            suites: fips_suites(&self.suites),
            tls12_suites: fips_tls12_suites(&self.tls12_suites),
            require_extended_master_secret: true,
            groups: fips_groups(&self.groups),
            ..self
        }
    }
}
