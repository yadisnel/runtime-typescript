//! The parts of a URL as a pattern writes them (URL Pattern Standard, section 3.1): each function gives the text that a
//! URL would have for a piece of a part, or nothing when no URL has it.

use super::encode::{USERINFO, encoded};
use super::host::Host;
use super::parser::{self, State};
use super::{Path, Url};

/// Whether a scheme is one that the URL Standard treats apart, such as `https`.
pub(crate) fn is_special(scheme: &str) -> bool {
    super::is_special(scheme)
}

/// The special schemes.
pub(crate) const SPECIAL: [&str; 6] = ["http", "https", "ws", "wss", "ftp", super::FILE];

/// Whether `port` is what `scheme` has when nothing is written.
pub(crate) fn is_default_port(scheme: &str, port: &str) -> bool {
    super::default_port(scheme).is_some_and(|default| default.to_string() == port)
}

fn dummy() -> Url {
    Url {
        scheme: "https".to_owned(),
        username: String::new(),
        password: String::new(),
        host: Some(Host::Domain("dummy.invalid".to_owned())),
        port: None,
        path: Path::Parts(Vec::new()),
        query: None,
        fragment: None,
    }
}

/// The dummy URL after reading `value` from `state`.
fn changed(mut url: Url, value: &str, state: State) -> Option<Url> {
    parser::change(&mut url, value, state).then_some(url)
}

pub(crate) fn protocol(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some(String::new());
    }
    Url::parse(&format!("{value}://dummy.invalid/"), None).map(|url| url.scheme)
}

/// A user or a password.
pub(crate) fn userinfo(value: &str) -> String {
    encoded(value, USERINFO)
}

pub(crate) fn hostname(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some(String::new());
    }
    changed(dummy(), value, State::Hostname)?.host.map(|host| host.to_string())
}

pub(crate) fn ipv6_hostname(value: &str) -> Option<String> {
    let is_right = value.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, '[' | ']' | ':'));
    is_right.then(|| value.to_ascii_lowercase())
}

pub(crate) fn port(value: &str) -> Option<String> {
    port_of(value, "")
}

/// A port with the scheme `protocol`, whose own port is an empty text.
pub(crate) fn port_of(value: &str, protocol: &str) -> Option<String> {
    if value.is_empty() {
        return Some(String::new());
    }
    let url = changed(Url { scheme: protocol.to_owned(), ..dummy() }, value, State::Port)?;
    Some(url.port.map(|port| port.to_string()).unwrap_or_default())
}

pub(crate) fn pathname(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some(String::new());
    }
    if value.starts_with('/') {
        return Some(changed(dummy(), value, State::PathStart)?.path.to_string());
    }
    // The dash keeps the parser from reading a piece that begins with a dot as a part of its own.
    let path = changed(dummy(), &format!("/-{value}"), State::PathStart)?.path.to_string();
    path.get(2..).map(str::to_owned)
}

pub(crate) fn opaque_pathname(value: &str) -> Option<String> {
    let url = Url { path: Path::Opaque(String::new()), ..dummy() };
    Some(changed(url, value, State::OpaquePath)?.path.to_string())
}

pub(crate) fn search(value: &str) -> Option<String> {
    changed(Url { query: Some(String::new()), ..dummy() }, value, State::Query)?.query
}

pub(crate) fn hash(value: &str) -> Option<String> {
    changed(Url { fragment: Some(String::new()), ..dummy() }, value, State::Fragment)?.fragment
}

impl Url {
    /// Whether the path is a text without parts, as that of `mailto:someone@example.com`.
    pub(crate) const fn has_opaque_path(&self) -> bool {
        matches!(self.path, Path::Opaque(_))
    }
}
