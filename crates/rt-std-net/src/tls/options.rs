//! The configurations of `rt-tls` for the options of the program.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use rt_tls::config::OcspPolicy;
use rt_tls::keyschedule::Secret;
use rt_tls::{CertifiedKey, ClientAuth, ClientConfig, ServerConfig, Ticket, Trust, Version};
use rt_x509::chain::CrlCheck;
use rt_x509::crl::Crl;
use rt_x509::key::PrivateKey;
use rt_x509::{AnchorLimits, Certificate, ocsp};

use super::random;
use crate::error::NetError;

/// How many configurations of clients a core keeps, and of how many servers each one keeps the sessions.
const KEPT: usize = 256;
/// How many sessions of a server wait for a connection.
const SESSIONS: usize = 4;
/// The variable that allows connections without a check of the certificate.
const INSECURE: &str = "RT_ALLOW_INSECURE_TLS";
/// Whether the program is a development build, which needs no variable.
static IS_DEVELOPMENT: AtomicBool = AtomicBool::new(false);

/// Lets the program connect without a check of the certificate when it asks for it, as a development build does.
pub fn allow_unchecked() {
    IS_DEVELOPMENT.store(true, Ordering::Relaxed);
}

/// Whether a connection may go without a check of the certificate.
fn may_be_unchecked() -> bool {
    IS_DEVELOPMENT.load(Ordering::Relaxed) || std::env::var_os(INSECURE).is_some_and(|value| value == "1")
}

/// What the program says of the connections of a client. The texts are PEM, and empty when they are not given.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClientOptions {
    /// The authorities, in place of those of `rt-roots`.
    pub ca: String,
    /// The certificate of the client with its chain.
    pub cert: String,
    /// The key of that certificate.
    pub key: String,
    /// The lists of revoked certificates.
    pub crl: String,
    /// The protocols, the preferred one first.
    pub alpn: Vec<String>,
    /// Whether TLS 1.2 is refused.
    pub only_13: bool,
    /// Whether any certificate is accepted.
    pub is_insecure: bool,
    /// What to do with the OCSP response.
    pub ocsp: Staples,
}

/// What to do with the OCSP response of a server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Staples {
    /// Checks the one that the server gives.
    #[default]
    Stapled,
    /// Refuses a server that gives none.
    Required,
    /// Asks for none.
    Off,
}

fn wrong(what: &str) -> NetError {
    NetError { code: "ERR_TLS_CONFIG", syscall: "tls", message: format!("tls ERR_TLS_CONFIG: {what}") }
}

fn certificates(pem: &str, name: &str) -> Result<Vec<Certificate>, NetError> {
    let read = Certificate::from_pem_all(pem).map_err(|e| wrong(&format!("`{name}` cannot be read: {e}")))?;
    if read.is_empty() { Err(wrong(&format!("`{name}` has no certificate"))) } else { Ok(read) }
}

/// The certificate of `cert`, with its chain, and its key, both in PEM.
///
/// # Errors
///
/// `ERR_TLS_CONFIG` with what is wrong.
pub fn identity(cert: &str, key: &str) -> Result<CertifiedKey, NetError> {
    let chain = certificates(cert, "cert")?;
    let key = PrivateKey::from_pem(key, None).map_err(|e| wrong(&format!("`key` cannot be read: {e}")))?;
    if chain.first().is_some_and(|first| first.public_key.to_spki() != key.public_key().to_spki()) {
        return Err(wrong("`key` is not the key of the first certificate of `cert`"));
    }
    Ok(CertifiedKey::new(chain, key))
}

type Roots = (Vec<Certificate>, Vec<AnchorLimits>);

/// The roots of `rt-roots` with their limits, read once in the process.
fn roots() -> Result<Trust, NetError> {
    static ROOTS: OnceLock<Result<Roots, rt_x509::Error>> = OnceLock::new();
    let read = ROOTS.get_or_init(|| rt_roots::anchors().map(|anchors| (anchors, rt_roots::limits())));
    let (anchors, limits) = read.as_ref().map_err(|e| wrong(&format!("the roots cannot be read: {e}")))?;
    Ok(Trust { limits: limits.clone(), ..Trust::anchors(anchors.clone()) })
}

fn trust(ca: &str, ca_name: &str, crl: &str, crl_name: &str) -> Result<Trust, NetError> {
    let trust = if ca.is_empty() { roots()? } else { Trust::anchors(certificates(ca, ca_name)?) };
    if crl.is_empty() {
        return Ok(trust);
    }
    let crls = Crl::from_pem_all(crl).map_err(|e| wrong(&format!("`{crl_name}` cannot be read: {e}")))?;
    Ok(Trust { crls, crl_check: CrlCheck::All, ..trust })
}

/// The names of the protocols, which have one byte for their length (RFC 7301, section 3.1).
fn protocols(names: &[String]) -> Result<Vec<Vec<u8>>, NetError> {
    if names.iter().any(|name| name.is_empty() || name.len() > usize::from(u8::MAX)) {
        return Err(wrong("a name of `alpn` has from 1 to 255 bytes"));
    }
    Ok(names.iter().map(|name| name.clone().into_bytes()).collect())
}

fn lowest(only_13: bool) -> Version {
    if only_13 { Version::Tls13 } else { Version::Tls12 }
}

fn client_config(options: &ClientOptions) -> Result<ClientConfig, NetError> {
    let trust = trust(&options.ca, "ca", &options.crl, "crl")?;
    let identity = match (options.cert.is_empty(), options.key.is_empty()) {
        (true, true) => None,
        (false, false) => Some(identity(&options.cert, &options.key)?),
        _ => return Err(wrong("`cert` and `key` go together")),
    };
    let ocsp = match options.ocsp {
        Staples::Stapled => OcspPolicy::WhenStapled,
        Staples::Required => OcspPolicy::Required,
        Staples::Off => OcspPolicy::Off,
    };
    let config = ClientConfig {
        alpn: protocols(&options.alpn)?,
        min_version: lowest(options.only_13),
        identity,
        ..ClientConfig::new(trust)
    };
    if !options.is_insecure {
        return Ok(ClientConfig { ocsp, ..config });
    }
    if !may_be_unchecked() {
        return Err(wrong(&format!("`insecureSkipVerify` needs {INSECURE}=1 in the environment")));
    }
    let trust = Trust { is_unchecked: true, ..config.trust };
    Ok(ClientConfig { ocsp: OcspPolicy::Off, trust, ..config })
}

/// The configuration of a client, with the sessions that its servers gave.
#[derive(Debug)]
pub(crate) struct Client {
    pub(crate) config: Arc<ClientConfig>,
    sessions: RefCell<BTreeMap<String, Vec<Ticket>>>,
}

thread_local! {
    static CLIENTS: RefCell<BTreeMap<ClientOptions, Rc<Client>>> = RefCell::default();
}

/// Makes room for one more.
fn make_room<K: Ord, V>(kept: &mut BTreeMap<K, V>) {
    if kept.len() >= KEPT {
        kept.clear();
    }
}

impl Client {
    /// The configuration for `options`, the same one in a core for the same options.
    pub(crate) fn of(options: ClientOptions) -> Result<Rc<Self>, NetError> {
        if let Some(client) = CLIENTS.with_borrow(|clients| clients.get(&options).cloned()) {
            return Ok(client);
        }
        let client = Rc::new(Self { config: Arc::new(client_config(&options)?), sessions: RefCell::default() });
        CLIENTS.with_borrow_mut(|clients| {
            make_room(clients);
            clients.insert(options, Rc::clone(&client));
        });
        Ok(client)
    }

    /// A session of the server `name`, for one connection: a second one with it could be told to be of the same client.
    pub(crate) fn session(&self, name: &str) -> Option<Ticket> {
        self.sessions.borrow_mut().get_mut(name).and_then(Vec::pop)
    }

    pub(crate) fn keep(&self, name: &str, tickets: Vec<Ticket>) {
        if tickets.is_empty() {
            return;
        }
        let mut sessions = self.sessions.borrow_mut();
        if !sessions.contains_key(name) {
            make_room(&mut sessions);
        }
        let of_server = sessions.entry(name.to_owned()).or_default();
        of_server.extend(tickets);
        let old = of_server.len().saturating_sub(SESSIONS);
        of_server.drain(..old);
    }
}

/// Forgets the configurations and the sessions of the core.
pub(crate) fn stop() {
    CLIENTS.take();
}

/// What the program says of a server. The texts are PEM, and empty when they are not given.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ServerOptions {
    pub(crate) cert: String,
    pub(crate) key: String,
    pub(crate) client_ca: String,
    pub(crate) client_crl: String,
    pub(crate) alpn: Vec<String>,
    pub(crate) only_13: bool,
    pub(crate) needs_client: bool,
    /// The DER response, empty when it is not given.
    pub(crate) ocsp: Vec<u8>,
}

pub(crate) fn server_config(options: &ServerOptions) -> Result<ServerConfig, NetError> {
    let identity = identity(&options.cert, &options.key)?;
    let ocsp = Some(options.ocsp.clone()).filter(|response| !response.is_empty());
    if let Some(response) = &ocsp {
        ocsp::read(response).map_err(|e| wrong(&format!("`ocspResponse` cannot be read: {e}")))?;
    }
    let config = ServerConfig {
        alpn: protocols(&options.alpn)?,
        min_version: lowest(options.only_13),
        ticket_key: Some(Secret(random::<32>()?.to_vec())),
        ..ServerConfig::new(CertifiedKey { ocsp, ..identity })
    };
    if options.client_ca.is_empty() {
        let unusable = options.needs_client || !options.client_crl.is_empty();
        return if unusable { Err(wrong("the certificates of the clients need `clientCa`")) } else { Ok(config) };
    }
    let trust = trust(&options.client_ca, "clientCa", &options.client_crl, "clientCrl")?;
    let client_auth = if options.needs_client { ClientAuth::Required } else { ClientAuth::Optional };
    Ok(ServerConfig { client_auth, trust, ..config })
}
