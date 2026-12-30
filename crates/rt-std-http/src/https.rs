//! What `[tls]` of `rt.toml` says of a server, and the site with its certificate (032 `contracts/api-acme.md`).

mod keeping;
pub mod redirect;
pub mod status;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use rt_std_encoding::{Base64, base64};
use rt_std_net::acme::External;
use rt_std_net::acme::challenges::Kind;
use rt_std_net::acme::keeper::{self, stored};
use rt_std_net::acme::site::Site;
use rt_std_net::acme::store::{Folder, StorageKey};

pub use keeping::{Files, Keeping, Renewing, now};

use crate::secure::PROTOCOLS;

/// The port of HTTPS, where a server with `auto` listens when the project says no other.
pub const HTTPS_PORT: u16 = 443;
/// That of plain HTTP.
pub const HTTP_PORT: u16 = 80;
/// The authorities with a name, and the URLs of their directories.
const AUTHORITIES: [(&str, &str); 3] = [
    ("letsencrypt", "https://acme-v02.api.letsencrypt.org/directory"),
    ("letsencrypt-staging", "https://acme-staging-v02.api.letsencrypt.org/directory"),
    ("zerossl", "https://acme.zerossl.com/v2/DV90"),
];
/// The start of `tls.storage` for a folder.
const FOLDER: &str = "dir:";

/// Where the certificate comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Two files in PEM.
    Files {
        /// The chain.
        cert: PathBuf,
        /// The key of its first certificate.
        key: PathBuf,
    },
    /// An authority of ACME.
    Authority(Box<Authority>),
}

/// What the project says of its authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authority {
    /// The URL of its directory.
    pub directory: String,
    /// Where it writes to whoever runs the server.
    pub email: Option<String>,
    /// The account of a customer, and the name of the secret with its key.
    pub account: Option<(String, String)>,
    /// The domains, at least one.
    pub domains: Vec<String>,
    /// The PEM of the certificates that sign that of the authority.
    pub roots: Option<PathBuf>,
    /// The folder of the records.
    pub storage: PathBuf,
    /// The name of the secret that seals them.
    pub storage_key: String,
}

/// The table `[tls]` of a server that speaks TLS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Https {
    /// Where the certificate comes from.
    pub source: Source,
    /// The port of plain HTTP that redirects.
    pub http_port: Option<u16>,
}

/// The secret `name`: what the variable of the environment with this name has, or the file at this path.
fn secret(name: &str) -> Result<String, String> {
    if let Ok(value) = std::env::var(name) {
        return Ok(value);
    }
    std::fs::read_to_string(name).map_err(|_| format!("there is no variable of the environment nor file `{name}`"))
}

fn directory(name: &str) -> Result<String, String> {
    if let Some((_, url)) = AUTHORITIES.iter().find(|(own, _)| *own == name) {
        return Ok((*url).to_owned());
    }
    if name.starts_with("https://") {
        return Ok(name.to_owned());
    }
    let names: Vec<String> = AUTHORITIES.iter().map(|(own, _)| format!("`{own}`")).collect();
    Err(format!("`tls.ca` is {} or the URL of a directory with https: `{name}` is none of them", names.join(", ")))
}

impl Https {
    /// What `text` gives for the keys of `rt.toml`; `None` for a server of plain HTTP.
    ///
    /// # Errors
    ///
    /// What is missing or wrong.
    pub fn of<'a>(text: impl Fn(&str) -> Option<&'a str>) -> Result<Option<Self>, String> {
        let given = |key: &str| text(key).filter(|value| !value.is_empty());
        let mode = given("tls.mode").unwrap_or(if given("tls.cert").is_some() { "files" } else { "off" });
        let needed = |key| given(key).ok_or_else(|| format!("`{key}` is missing: `tls.mode = \"{mode}\"` needs it"));
        let source = match mode {
            "off" => return Ok(None),
            "files" => Source::Files { cert: needed("tls.cert")?.into(), key: needed("tls.key")?.into() },
            _ => Source::Authority(Box::new(Authority {
                directory: directory(given("tls.ca").unwrap_or(AUTHORITIES[0].0))?,
                email: given("tls.email").map(str::to_owned),
                account: match given("tls.ca_account") {
                    Some(id) => Some((id.to_owned(), needed("tls.ca_account_key")?.to_owned())),
                    None => None,
                },
                domains: needed("tls.domains")?.split(',').map(str::to_ascii_lowercase).collect(),
                roots: given("tls.ca_roots").map(PathBuf::from),
                storage: folder_of(needed("tls.storage")?)?,
                storage_key: needed("tls.storage_key")?.to_owned(),
            })),
        };
        let usual = if matches!(source, Source::Files { .. }) { 0 } else { HTTP_PORT };
        let port = match given("tls.http_port") {
            Some(port) => port.parse().map_err(|_| format!("`tls.http_port` is no port: `{port}`"))?,
            None => usual,
        };
        Ok(Some(Self { source, http_port: Some(port).filter(|port| *port != 0) }))
    }

    /// Reads the certificate that there is. It blocks, so it goes before the server listens.
    ///
    /// # Errors
    ///
    /// Why the server cannot start.
    pub fn open(&self) -> Result<Served, String> {
        let alpn = PROTOCOLS.map(<[u8]>::to_vec).to_vec();
        match &self.source {
            Source::Files { cert, key } => {
                let site = Site::new("", Vec::new(), alpn).map_err(|error| error.to_string())?;
                let site = Arc::new(site);
                let files = Files::open(cert, key, Arc::clone(&site))?;
                Ok(Served { site, http_port: self.http_port, keeping: Keeping::Files(files) })
            }
            Source::Authority(authority) => {
                let kinds = [Some(Kind::TlsAlpn01), self.http_port.map(|_| Kind::Http01)];
                let domain = authority.domains.first().map_or("", String::as_str);
                let site = Site::new(domain, kinds.into_iter().flatten().collect(), alpn);
                let site = Arc::new(site.map_err(|error| error.to_string())?);
                let folder = authority.folder()?;
                let kept =
                    stored(&folder, &authority.domains).map_err(|error| in_storage(&authority.storage, &error))?;
                if let Some(identity) = kept {
                    site.serve(identity);
                }
                let roots = match &authority.roots {
                    Some(path) => read(path)?,
                    None => String::new(),
                };
                let keeping = Keeping::Authority {
                    settings: authority.settings()?,
                    folder,
                    roots,
                    storage: authority.storage.clone(),
                };
                Ok(Served { site, http_port: self.http_port, keeping })
            }
        }
    }
}

fn in_storage(path: &Path, error: &dyn std::fmt::Display) -> String {
    format!("the certificates in `{}` cannot be read: {error}", path.display())
}

/// The text of a file that the project names.
fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("`{}` cannot be read: {error}", path.display()))
}

/// The folder that `tls.storage` names.
///
/// # Errors
///
/// What the key takes.
pub fn folder_of(storage: &str) -> Result<PathBuf, String> {
    let path = storage.strip_prefix(FOLDER).filter(|path| !path.is_empty());
    path.map(PathBuf::from)
        .ok_or_else(|| format!("`tls.storage` is `{FOLDER}` and the path of a folder: `{storage}` is not"))
}

impl Authority {
    fn folder(&self) -> Result<Folder, String> {
        let key = StorageKey::parse(&secret(&self.storage_key)?).map_err(|error| error.to_string())?;
        Folder::open(&self.storage, key).map_err(|error| in_storage(&self.storage, &error))
    }

    fn settings(&self) -> Result<keeper::Settings, String> {
        let external = match &self.account {
            Some((id, name)) => {
                let text = secret(name)?;
                let key = base64::decode(text.trim().as_bytes(), Base64 { url: true, strict: false });
                let key = key.map_err(|_| format!("the secret `{name}` is not a key in base64url"))?;
                Some(External { id: id.clone(), key: key.into() })
            }
            None => None,
        };
        let (directory, email) = (self.directory.clone(), self.email.clone());
        Ok(keeper::Settings { directory, email, external, domains: self.domains.clone() })
    }
}

/// A server with TLS, which its cores share.
#[derive(Debug)]
pub struct Served {
    /// The certificate and the proofs.
    pub site: Arc<Site>,
    /// The port of plain HTTP that redirects.
    pub http_port: Option<u16>,
    /// What keeps the certificate.
    pub keeping: Keeping,
}

static SERVED: OnceLock<Result<Option<Served>, String>> = OnceLock::new();

/// The server with TLS of this process, which the first core that asks opens with what `text` gives.
///
/// # Errors
///
/// Why the server cannot start.
pub fn served<'a>(text: impl Fn(&str) -> Option<&'a str>) -> Result<Option<&'static Served>, String> {
    let served = SERVED.get_or_init(|| Https::of(text)?.map(|https| https.open()).transpose());
    served.as_ref().map(Option::as_ref).map_err(Clone::clone)
}

/// The domains of the certificate that this process serves and the second since 1970 when it ends.
#[must_use]
pub fn expiry() -> Option<(Vec<String>, i64)> {
    let certificate = SERVED.get()?.as_ref().ok()?.as_ref()?.site.certificate()?;
    Some((status::domains(&certificate), certificate.not_after))
}
