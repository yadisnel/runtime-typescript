//! Who keeps the certificate of a site: it reads the stored one, renews it before its end and
//! asks for its OCSP response. The processes with the same folder ask for one certificate between them, and any of them
//! shows the proofs, because the authority may reach any. Every time is in seconds since 1970.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use rt_std_crypto::random::Pool;
use rt_tls::CertifiedKey;
use rt_x509::pem::{encode, label};
use rt_x509::{Certificate, PrivateKey, verify_hostname};

use super::challenges::{Kind, Proof, from_text, to_text};
use super::jose::new_key;
use super::renew::{Validity, retry};
use super::site::Site;
use super::store::{self, Claim, Folder};
use super::{AccountKey, Client, External, Host, Solver};
use crate::tls::{self, Stapler};

/// The record with the key of the account.
const ACCOUNT: &str = "account.key";
/// The record with the proofs of the process that asks for a certificate.
const PROOFS: &str = "proofs";
/// How often a process reads what the others left in the folder, in seconds.
pub const LOOK: i64 = 5;
/// How long the proofs are in the folder before the authority looks for them, so that every process has read them.
const PROOFS_WAIT: Duration = Duration::from_secs(7);

/// What the program says of its certificates.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The URL of the directory of the authority.
    pub directory: String,
    /// Where the authority writes to whoever runs the server.
    pub email: Option<String>,
    /// The account of a customer.
    pub external: Option<External>,
    /// The domains, at least one. The first one names the record of the certificate.
    pub domains: Vec<String>,
}

/// Why there is no new certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The authority gave none.
    Authority(super::Error),
    /// The records are not read or written.
    Store(store::Error),
    /// The thread that reads and writes the records did not end.
    Stopped,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authority(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
            Self::Stopped => f.write_str("the storage of the certificates did not answer"),
        }
    }
}

impl std::error::Error for Error {}

impl From<super::Error> for Error {
    fn from(error: super::Error) -> Self {
        Self::Authority(error)
    }
}

impl From<store::Error> for Error {
    fn from(error: store::Error) -> Self {
        Self::Store(error)
    }
}

/// What a step did, for the log and for `rt tls status`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Happened {
    /// The site serves the certificate of the storage, which ends at this time.
    Loaded(i64),
    /// The site serves a new certificate, which ends at this time.
    Issued(i64),
    /// There is no new certificate.
    Failed {
        /// Why.
        error: Error,
        /// Whether it is an error in the log and not a warning.
        is_error: bool,
    },
    /// There is no new OCSP response, and the site goes on with the last one until its end.
    NotStapled {
        /// Why.
        error: tls::Error,
        /// Whether it is an error in the log and not a warning.
        is_error: bool,
    },
}

/// Who shows the proofs in every process with the folder.
struct Everywhere<'a, H> {
    host: &'a H,
    folder: &'a Folder,
    site: &'a Site,
}

impl<H> Everywhere<'_, H> {
    /// Leaves the proofs of this process to the others.
    async fn leave(&self) -> Result<(), Error> {
        let (folder, text) = (self.folder.clone(), to_text(&self.site.proofs()));
        blocking(move || folder.write(PROOFS, text.as_bytes(), &mut Pool::new())).await
    }
}

impl<H: Host> Solver for Everywhere<'_, H> {
    fn kinds(&self) -> &[Kind] {
        self.site.kinds()
    }

    async fn show(&self, proof: &Proof) -> Result<(), String> {
        self.site.show(proof).await?;
        self.leave().await.map_err(|error| error.to_string())?;
        self.host.sleep(PROOFS_WAIT).await;
        Ok(())
    }

    async fn hide(&self, proof: &Proof) {
        self.site.hide(proof).await;
        // A proof that stays in the folder is of a request that has ended: it proves nothing to anybody else.
        let _ = self.leave().await;
    }
}

/// The certificate that the site serves.
#[derive(Debug)]
struct Current {
    identity: CertifiedKey,
    validity: Validity,
    /// Who asks for its OCSP response, if its authority has one.
    stapler: Result<Option<Stapler>, tls::Error>,
    /// Whether the authority says that no client may take it any more.
    is_revoked: bool,
}

/// The keeper of the certificate of a site, in one core of one process.
#[derive(Debug)]
pub struct Keeper<H> {
    host: H,
    settings: Settings,
    folder: Folder,
    site: Arc<Site>,
    current: Option<Current>,
    failures: u32,
    renews: i64,
    staples: i64,
}

/// Runs what blocks away from the core.
#[cfg(target_os = "linux")]
async fn blocking<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, store::Error> + Send + 'static,
) -> Result<T, Error> {
    if rt_engine::engine::core::reactor::engine_is_ready() {
        return Ok(rt_runtime::spawn_blocking(call).await.map_err(|_| Error::Stopped)??);
    }
    Ok(call()?)
}

/// Runs what blocks at once: only Linux has cores.
#[cfg(not(target_os = "linux"))]
fn blocking<T>(call: impl FnOnce() -> Result<T, store::Error>) -> std::future::Ready<Result<T, Error>> {
    std::future::ready(call().map_err(Error::Store))
}

fn noise() -> Result<u64, Error> {
    Pool::new().array().map(u64::from_ne_bytes).map_err(|_| super::Error::Key.into())
}

fn pem_of(key: &PrivateKey) -> String {
    encode(label::PRIVATE_KEY, &rt_std_crypto::Secret::from(key.to_pkcs8()))
}

/// The name of the record with the certificate of `domains`.
fn record_of(domains: &[String]) -> String {
    format!("{}.pem", domains.first().map_or("", String::as_str))
}

/// The certificate of `domains` that a process left in `folder`, if it is of all of them. It blocks.
///
/// # Errors
///
/// Why the record is not read.
pub fn stored(folder: &Folder, domains: &[String]) -> Result<Option<CertifiedKey>, store::Error> {
    let Some(record) = folder.read(&record_of(domains))? else { return Ok(None) };
    let Ok(text) = std::str::from_utf8(&record) else { return Ok(None) };
    let (Ok(chain), Ok(key)) = (Certificate::from_pem_all(text), PrivateKey::from_pem(text, None)) else {
        return Ok(None);
    };
    let is_of_all = chain.first().is_some_and(|first| {
        first.public_key == key.public_key() && domains.iter().all(|domain| verify_hostname(first, domain).is_ok())
    });
    Ok(is_of_all.then(|| CertifiedKey::new(chain, key)))
}

impl<H: Host + Clone> Keeper<H> {
    /// The keeper of `site`, whose first step is due at once.
    #[must_use]
    pub fn new(host: H, settings: Settings, folder: Folder, site: Arc<Site>) -> Self {
        Self { host, settings, folder, site, current: None, failures: 0, renews: i64::MIN, staples: i64::MAX }
    }

    /// Shows the proofs that another process left in the folder. It is called every [`LOOK`] seconds.
    ///
    /// # Errors
    ///
    /// Why they are not read or shown.
    pub async fn look(&self) -> Result<(), Error> {
        let folder = self.folder.clone();
        let left = blocking(move || folder.read(PROOFS)).await?;
        let proofs = left.map(|text| from_text(&String::from_utf8_lossy(&text))).unwrap_or_default();
        Ok(self.site.show_of_others(&proofs)?)
    }

    /// Does what is due at `now`, and gives the time of the next step. `ask` is that of [`Stapler::refresh`].
    pub async fn step(
        &mut self,
        now: i64,
        ask: impl AsyncFn(&str, Vec<u8>) -> Result<Vec<u8>, String>,
    ) -> (i64, Vec<Happened>) {
        let mut happened = Vec::new();
        if now >= self.renews {
            happened.extend(match Box::pin(self.renew(now)).await {
                Ok(done) => {
                    self.failures = 0;
                    done
                }
                Err(error) => Some(self.put_off(now, error)),
            });
        }
        if now >= self.staples {
            happened.extend(self.staple(now, ask).await);
        }
        (self.renews.min(self.staples), happened)
    }

    /// Chooses the time of the next attempt after a failure.
    fn put_off(&mut self, now: i64, error: Error) -> Happened {
        self.failures = self.failures.saturating_add(1);
        let asked = if let Error::Authority(error) = &error { error.retry_after() } else { None::<Duration> };
        let validity = self.current.as_ref().map(|current| current.validity);
        let next = retry(self.failures, now, validity, asked, noise().unwrap_or_default());
        self.renews = next.at;
        Happened::Failed { error, is_error: next.is_error }
    }

    /// Serves the stored certificate when it is good for long, as after another process renewed it, or a new one. While
    /// another process asks for it, there is nothing to say.
    async fn renew(&mut self, now: i64) -> Result<Option<Happened>, Error> {
        if let Some(loaded) = self.load(now).await? {
            return Ok(Some(loaded));
        }
        let folder = self.folder.clone();
        let Some(claim) = blocking(move || folder.claim()).await? else {
            self.renews = now + LOOK;
            return Ok(None);
        };
        // The process that had the claim may have left the certificate just before.
        if let Some(loaded) = self.load(now).await? {
            return Ok(Some(loaded));
        }
        self.issue(now, claim).await.map(Some)
    }

    /// Serves the stored certificate, and says so when its renewal is not due.
    async fn load(&mut self, now: i64) -> Result<Option<Happened>, Error> {
        let revoked = self.current.as_ref().filter(|current| current.is_revoked);
        let revoked = revoked.map(|current| current.identity.key.public_key());
        let (folder, domains) = (self.folder.clone(), self.settings.domains.clone());
        let kept = blocking(move || stored(&folder, &domains)).await?;
        if let Some(CertifiedKey { chain, key, .. }) = kept.filter(|kept| Some(kept.key.public_key()) != revoked) {
            let end = self.serve(chain, key, now)?;
            if self.renews > now {
                return Ok(Some(Happened::Loaded(end)));
            }
        }
        Ok(None)
    }

    /// Asks the authority for a certificate, stores it and serves it.
    async fn issue(&mut self, now: i64, _claim: Claim) -> Result<Happened, Error> {
        let account = self.account().await?;
        let Settings { directory, email, external, domains } = &self.settings;
        let client = Client::open(self.host.clone(), directory, account, email.as_deref(), external.as_ref()).await?;
        let key = new_key(&mut Pool::new())?;
        let solver = Everywhere { host: &self.host, folder: &self.folder, site: &self.site };
        let issued = client.obtain(domains, &key, &solver).await?;
        let record = rt_std_crypto::Secret::from((pem_of(&key) + &issued.chain).into_bytes());
        let (folder, name) = (self.folder.clone(), record_of(domains));
        // A certificate that is not stored would be asked for again after each start, until the authority refuses.
        blocking(move || folder.write(&name, &record, &mut Pool::new())).await?;
        let chain = Certificate::from_pem_all(&issued.chain).map_err(|_| super::Error::Response("is not a chain"))?;
        self.serve(chain, key, now).map(Happened::Issued)
    }

    /// The account of the storage, or a new one.
    async fn account(&self) -> Result<AccountKey, Error> {
        let folder = self.folder.clone();
        if let Some(pem) = blocking(move || folder.read(ACCOUNT)).await? {
            return Ok(AccountKey::from_pem(&String::from_utf8_lossy(&pem))?);
        }
        let account = AccountKey::generate(&mut Pool::new())?;
        let (folder, pem) = (self.folder.clone(), account.to_pem());
        blocking(move || folder.write(ACCOUNT, &pem, &mut Pool::new())).await?;
        Ok(account)
    }

    /// Serves a certificate, chooses the time to renew it and gives its end.
    fn serve(&mut self, chain: Vec<Certificate>, key: PrivateKey, now: i64) -> Result<i64, Error> {
        let first = chain.first().ok_or(super::Error::Response("is not a chain"))?;
        let validity = Validity { not_before: first.not_before, not_after: first.not_after };
        // A renewal that is due does not wait for the noise.
        self.renews = if validity.renewal(0) > now { validity.renewal(noise()?) } else { now };
        // The one that it serves already goes on with its OCSP response.
        let is_served = |current: &Current| {
            current.identity.chain.iter().map(Certificate::der).eq(chain.iter().map(Certificate::der))
        };
        if self.current.as_ref().is_some_and(is_served) {
            return Ok(validity.not_after);
        }
        let stapler = Stapler::new(&chain);
        self.staples = if matches!(stapler, Ok(None)) { i64::MAX } else { now };
        let identity = CertifiedKey::new(chain, key);
        if validity.not_after > now {
            self.site.serve(identity.clone());
            self.current = Some(Current { identity, validity, stapler, is_revoked: false });
        }
        Ok(validity.not_after)
    }

    async fn staple(
        &mut self,
        now: i64,
        ask: impl AsyncFn(&str, Vec<u8>) -> Result<Vec<u8>, String>,
    ) -> Option<Happened> {
        self.staples = i64::MAX;
        let Current { identity, stapler, is_revoked, .. } = self.current.as_mut()?;
        let stapler = match stapler {
            Ok(stapler) => stapler.as_mut()?,
            // It needs a response and does not say who gives it.
            Err(error) => return Some(Happened::NotStapled { error: error.clone(), is_error: true }),
        };
        let result = stapler.refresh(now, ask).await;
        self.staples = stapler.next(now, &result);
        let ocsp = stapler.response(now).map(<[u8]>::to_vec);
        self.site.serve(CertifiedKey { ocsp, ..identity.clone() });
        let error = result.err()?;
        let is_error = stapler.is_error(&error);
        if matches!(error, tls::Error::Revoked(_)) && !std::mem::replace(is_revoked, true) {
            self.renews = now;
        }
        Some(Happened::NotStapled { error, is_error })
    }
}
