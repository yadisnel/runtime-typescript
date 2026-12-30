//! What keeps the certificate of a server while it runs, in one core of the process.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_std_net::acme::keeper::{Happened, Keeper, Settings};
use rt_std_net::acme::site::Site;
use rt_std_net::acme::store::Folder;
use rt_std_net::tls::identity;

use super::read;
use super::status::{Attempt, Status};
use crate::authority;
use crate::date;

/// The longest wait between two steps: the clock of the system may change during a longer one.
const LONGEST_WAIT: i64 = 3_600;

/// The certificate of two files, which are read again when they change.
#[derive(Debug)]
pub struct Files {
    cert: PathBuf,
    key: PathBuf,
    site: Arc<Site>,
}

/// What the files have.
type Texts = (String, String);

impl Files {
    /// Serves the certificate of the files `cert` and `key`.
    ///
    /// # Errors
    ///
    /// Why they are not one.
    pub fn open(cert: &Path, key: &Path, site: Arc<Site>) -> Result<Self, String> {
        let files = Self { cert: cert.to_owned(), key: key.to_owned(), site };
        files.serve(&files.read()?)?;
        Ok(files)
    }

    /// What the files have now. It blocks.
    ///
    /// # Errors
    ///
    /// The one that is not read.
    pub fn read(&self) -> Result<Texts, String> {
        Ok((read(&self.cert)?, read(&self.key)?))
    }

    /// Serves another certificate to the handshakes from now on.
    ///
    /// # Errors
    ///
    /// Why the texts are not a certificate with its key, and then the one before stays.
    pub fn serve(&self, (cert, key): &Texts) -> Result<(), String> {
        let identity = identity(cert, key).map_err(|error| error.message)?;
        self.site.serve(identity);
        Ok(())
    }
}

/// How the certificate is kept.
#[derive(Debug)]
pub enum Keeping {
    /// Somebody else writes the files.
    Files(Files),
    /// The process asks an authority for it.
    Authority {
        /// What the project says of its certificates.
        settings: Settings,
        /// The records.
        folder: Folder,
        /// The PEM of the certificates that sign that of the authority, empty for those of the system.
        roots: String,
        /// The folder of the records, where the status goes too.
        storage: PathBuf,
    },
}

/// The seconds since 1970.
#[must_use]
pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// What the log says of `happened` to the certificate of `domain`.
fn line(domain: &str, happened: &Happened) -> Option<String> {
    let level = |is_error| if is_error { "error" } else { "warning" };
    match happened {
        Happened::Loaded(_) => None,
        Happened::Issued(ends) => Some(format!("{domain} has a new certificate until {}", date::written(*ends))),
        Happened::Failed { error, is_error } => {
            Some(format!("{}: there is no new certificate of {domain}: {error}", level(*is_error)))
        }
        Happened::NotStapled { error, is_error } => {
            Some(format!("{}: there is no new OCSP response for {domain}: {error}", level(*is_error)))
        }
    }
}

/// The status after `happened` at `at`.
fn after(status: Status, happened: &[Happened], at: i64) -> Status {
    let attempt = happened.iter().rev().find_map(|happened| match happened {
        Happened::Issued(_) => Some(Attempt { at, error: None }),
        Happened::Failed { error, .. } => Some(Attempt { at, error: Some(error.to_string()) }),
        Happened::Loaded(_) | Happened::NotStapled { .. } => None,
    });
    Status { attempt: attempt.or(status.attempt), ..status }
}

/// An authority and the certificate that it gives, one step at a time.
#[derive(Debug)]
pub struct Renewing {
    keeper: Keeper<authority::Authority>,
    authority: authority::Authority,
    site: Arc<Site>,
    domains: Vec<String>,
    /// How the certificate is.
    pub status: Status,
}

impl Renewing {
    /// Who keeps the certificate of `site`.
    #[must_use]
    pub fn new(settings: Settings, folder: Folder, roots: String, site: Arc<Site>) -> Self {
        let (authority, domains) = (authority::Authority::new(roots), settings.domains.clone());
        let keeper = Keeper::new(authority.clone(), settings, folder, Arc::clone(&site));
        Self { keeper, authority, site, status: Status { domains: domains.clone(), ..Status::default() }, domains }
    }

    /// Does what is due at `now`: how long to wait for the next step, and the lines for the log. The status is another
    /// when there are lines.
    pub async fn step(&mut self, now: i64) -> (Duration, Vec<String>) {
        let ask = async |url: &str, body: Vec<u8>| self.authority.ask_ocsp(url, body).await;
        let (next, happened) = Box::pin(self.keeper.step(now, ask)).await;
        let status = after(std::mem::take(&mut self.status), &happened, now);
        self.status = match self.site.certificate() {
            Some(certificate) => status.with(&certificate),
            None => status,
        };
        let domain = self.domains.first().map_or("", String::as_str);
        let lines = happened.iter().filter_map(|happened| line(domain, happened)).collect();
        let wait = next.saturating_sub(now).clamp(1, LONGEST_WAIT);
        (Duration::from_secs(wait.unsigned_abs()), lines)
    }
}
