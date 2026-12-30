//! What the cores of a server share about its domains: the certificate and the proofs for the authority (032 FR-009).

use std::future::ready;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use rt_std_crypto::random::Pool;
use rt_tls::keyschedule::Secret;
use rt_tls::{CertifiedKey, ProofIdentity, ServerConfig, Version};
use rt_x509::Certificate;

use super::challenges::{ALPN, Kind, Proof, answer};
use super::{Error, Solver};

/// The server of some domains. Its certificate changes for the handshakes that start afterwards, and the open connections
/// go on.
#[derive(Debug)]
pub struct Site {
    kinds: Vec<Kind>,
    parts: Mutex<Parts>,
    current: RwLock<Arc<ServerConfig>>,
}

/// A proof, with the certificate of one of `tls-alpn-01`.
type Shown = (Proof, Option<ProofIdentity>);

/// What a configuration is made of.
#[derive(Debug)]
struct Parts {
    base: ServerConfig,
    proofs: Vec<Shown>,
    /// Those of the process that asks for the certificate, when it is another one.
    of_others: Vec<Shown>,
    /// Whether the certificate is of an authority, and not the one that the site signs itself.
    is_certified: bool,
}

impl Parts {
    fn all(&self) -> impl Iterator<Item = &Shown> {
        self.proofs.iter().chain(&self.of_others)
    }

    fn config(&self) -> Arc<ServerConfig> {
        let proofs = self.all().filter_map(|(_, identity)| identity.clone()).collect();
        Arc::new(ServerConfig { proofs, ..self.base.clone() })
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

impl Site {
    /// The site of `domain`, which can show the proofs of `kinds`, the best one first, and speaks the protocols of `alpn`.
    /// Until its first certificate it has one that it signs itself.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] when the system gives no random bytes.
    pub fn new(domain: &str, kinds: Vec<Kind>, alpn: Vec<Vec<u8>>) -> Result<Self, Error> {
        let mut random = Pool::new();
        let token = String::new();
        let own = Proof { kind: Kind::TlsAlpn01, domain: domain.to_owned(), authorization: token.clone(), token };
        let (certificate, key) = own.certificate(now(), &mut random)?;
        let ticket_key = random.array::<32>().map_err(|_| Error::Key)?;
        let base = ServerConfig {
            alpn,
            min_version: Version::Tls12,
            ticket_key: Some(Secret(ticket_key.to_vec())),
            ..ServerConfig::new(CertifiedKey::new(vec![certificate], key))
        };
        let parts = Parts { base, proofs: Vec::new(), of_others: Vec::new(), is_certified: false };
        Ok(Self { kinds, current: RwLock::new(parts.config()), parts: Mutex::new(parts) })
    }

    /// The configuration for the next handshake. A connection that agrees on [`ALPN`] is of the authority, which asks for
    /// nothing else: the server closes it after the handshake (RFC 8737, section 3).
    #[must_use]
    pub fn config(&self) -> Arc<ServerConfig> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// The body of the response to a path under [`super::challenges::ROUTE`], on port 80.
    #[must_use]
    pub fn answer(&self, path: &str) -> Option<String> {
        let proofs: Vec<Proof> = self.parts().all().map(|(proof, _)| proof.clone()).collect();
        answer(path, &proofs).map(str::to_owned)
    }

    /// Serves another certificate from now on.
    pub fn serve(&self, identity: CertifiedKey) {
        self.change(|parts| {
            parts.base.identity = identity;
            parts.is_certified = true;
        });
    }

    /// The certificate that the site serves, unless it is still the one that it signs itself.
    #[must_use]
    pub fn certificate(&self) -> Option<Certificate> {
        let parts = self.parts();
        parts.base.identity.chain.first().filter(|_| parts.is_certified).cloned()
    }

    /// The proofs that this process shows for its own request.
    pub(super) fn proofs(&self) -> Vec<Proof> {
        self.parts().proofs.iter().map(|(proof, _)| proof.clone()).collect()
    }

    /// Shows `proofs` for another process, which asks for the certificate, and no other ones of it.
    pub(super) fn show_of_others(&self, proofs: &[Proof]) -> Result<(), Error> {
        if self.parts().of_others.iter().map(|(proof, _)| proof).eq(proofs) {
            return Ok(());
        }
        let shown = |proof: &Proof| Ok((proof.clone(), Self::identity_of(proof)?));
        let of_others = proofs.iter().map(shown).collect::<Result<_, Error>>()?;
        self.change(|parts| parts.of_others = of_others);
        Ok(())
    }

    fn parts(&self) -> MutexGuard<'_, Parts> {
        // Nothing between the changes of the parts can fail, so they are whole after any panic.
        self.parts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Parts)) {
        let mut parts = self.parts();
        change(&mut parts);
        // The parts stay locked, so the last change is also the last configuration.
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = parts.config();
    }

    fn identity_of(proof: &Proof) -> Result<Option<ProofIdentity>, Error> {
        if proof.kind == Kind::Http01 {
            return Ok(None);
        }
        let (certificate, key) = proof.certificate(now(), &mut Pool::new())?;
        let identity = CertifiedKey::new(vec![certificate], key);
        Ok(Some(ProofIdentity { protocol: ALPN.to_vec(), name: proof.domain.clone(), identity }))
    }
}

impl Solver for Site {
    fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    fn show(&self, proof: &Proof) -> impl Future<Output = Result<(), String>> {
        let identity = Self::identity_of(proof).map_err(|error| error.to_string());
        ready(identity.map(|identity| self.change(|parts| parts.proofs.push((proof.clone(), identity)))))
    }

    fn hide(&self, proof: &Proof) -> impl Future<Output = ()> {
        self.change(|parts| parts.proofs.retain(|(shown, _)| shown != proof));
        ready(())
    }
}
