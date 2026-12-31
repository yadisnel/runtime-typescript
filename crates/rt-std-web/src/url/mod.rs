//! URLs as the URL Standard of WHATWG reads, changes and writes them.

pub(crate) mod component;
pub(crate) mod encode;
mod host;
mod parser;
mod written;

use std::fmt::{self, Write as _};
use std::ops::Range;

pub use encode::{form_pairs, form_text};
pub use host::Host;
use parser::State;
pub use written::is_written;

/// The path of a URL.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Path {
    /// What follows the scheme of a URL such as `mailto:someone@example.com`.
    Opaque(String),
    /// The parts that slashes divide.
    Parts(Vec<String>),
}

/// A URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    scheme: String,
    username: String,
    password: String,
    host: Option<Host>,
    port: Option<u16>,
    path: Path,
    query: Option<String>,
    fragment: Option<String>,
}

/// A part of a URL that a program changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// `https:`.
    Protocol,
    /// The user.
    Username,
    /// The password.
    Password,
    /// The host and the port.
    Host,
    /// The host.
    Hostname,
    /// The port; empty when it is the one of the scheme.
    Port,
    /// The path.
    Pathname,
    /// The query, with its `?`.
    Search,
    /// The fragment, with its `#`.
    Hash,
}

impl Part {
    /// Every part.
    pub const ALL: [Self; 9] = [
        Self::Protocol,
        Self::Username,
        Self::Password,
        Self::Host,
        Self::Hostname,
        Self::Port,
        Self::Pathname,
        Self::Search,
        Self::Hash,
    ];
}

/// The scheme of the files, which is special and has no port.
const FILE: &str = "file";

/// The port of a special scheme that has one.
fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

fn is_special(scheme: &str) -> bool {
    scheme == FILE || default_port(scheme).is_some()
}

impl Url {
    /// Reads a URL, from `base` when it is relative. Nothing when it is not one.
    #[must_use]
    pub fn parse(text: &str, base: Option<&Self>) -> Option<Self> {
        parser::parse(text, base)
    }

    fn is_special(&self) -> bool {
        is_special(&self.scheme)
    }

    fn has_credentials(&self) -> bool {
        !self.username.is_empty() || !self.password.is_empty()
    }

    /// Whether the URL has no place for a user or for a port.
    fn is_without_authority(&self) -> bool {
        matches!(self.host, None | Some(Host::Empty)) || self.scheme == FILE
    }

    /// The host.
    #[must_use]
    pub const fn host(&self) -> Option<&Host> {
        self.host.as_ref()
    }

    /// The port that the URL writes, or the one of its scheme.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.port.or_else(|| default_port(&self.scheme))
    }

    /// The text of a part.
    #[must_use]
    pub fn part(&self, part: Part) -> String {
        let marked = |mark: char, text: Option<&String>| match text {
            Some(text) if !text.is_empty() => format!("{mark}{text}"),
            _ => String::new(),
        };
        let host = || self.host.as_ref().map(ToString::to_string).unwrap_or_default();
        match part {
            Part::Protocol => format!("{}:", self.scheme),
            Part::Username => self.username.clone(),
            Part::Password => self.password.clone(),
            Part::Host => self.port.map_or_else(host, |port| format!("{}:{port}", host())),
            Part::Hostname => host(),
            Part::Port => self.port.map(|port| port.to_string()).unwrap_or_default(),
            Part::Pathname => self.path.to_string(),
            Part::Search => marked('?', self.query.as_ref()),
            Part::Hash => marked('#', self.fragment.as_ref()),
        }
    }

    /// The origin: the scheme, the host and the port, or `null` when the URL has none that others may share.
    #[must_use]
    pub fn origin(&self) -> String {
        if self.scheme == "blob" {
            let inside = Self::parse(&self.path.to_string(), None);
            let inside = inside.filter(|url| matches!(url.scheme.as_str(), "http" | "https"));
            return inside.map_or_else(|| "null".to_owned(), |url| url.origin());
        }
        if default_port(&self.scheme).is_some() {
            return format!("{}://{}", self.scheme, self.part(Part::Host));
        }
        "null".to_owned()
    }

    /// Changes a part to what `value` says. What is not right for the part leaves it as it was.
    pub fn set(&mut self, part: Part, value: &str) {
        let is_opaque = matches!(self.path, Path::Opaque(_));
        match part {
            Part::Protocol => self.change(&format!("{value}:"), State::SchemeStart),
            Part::Username | Part::Password | Part::Port if self.is_without_authority() => {}
            Part::Username => self.username = encode::encoded(value, encode::USERINFO),
            Part::Password => self.password = encode::encoded(value, encode::USERINFO),
            Part::Host | Part::Hostname | Part::Pathname if is_opaque => {}
            Part::Host => self.change(value, State::Host),
            Part::Hostname => self.change(value, State::Hostname),
            Part::Port if value.is_empty() => self.port = None,
            Part::Port => self.change(value, State::Port),
            Part::Pathname => {
                self.path = Path::Parts(Vec::new());
                self.change(value, State::PathStart);
            }
            Part::Search => {
                self.query = (!value.is_empty()).then(String::new);
                self.change(value.strip_prefix('?').unwrap_or(value), State::Query);
            }
            Part::Hash => {
                self.fragment = (!value.is_empty()).then(String::new);
                self.change(value.strip_prefix('#').unwrap_or(value), State::Fragment);
            }
        }
    }

    /// What is not right leaves the URL as the parser has it, and the program is not told.
    fn change(&mut self, text: &str, state: State) {
        parser::change(self, text, state);
    }

    /// Changes the query to the text that a list of names and values gives, which has only characters that a query has.
    /// An empty text leaves the URL without a query.
    pub fn set_query(&mut self, text: &str) {
        self.query = (!text.is_empty()).then(|| text.to_owned());
    }
}

/// Where each part is in `href`, the text that a URL writes, in the order of [`Part::ALL`]. A part that a URL lacks, and
/// a query or a fragment without characters, is empty.
#[must_use]
pub fn places(href: &str) -> [Range<usize>; 9] {
    let bytes = href.as_bytes();
    let from = |start: usize, marks: &[u8]| {
        bytes[start..].iter().position(|byte| marks.contains(byte)).map_or(href.len(), |at| start + at)
    };
    let scheme = from(0, b":") + 1;
    let hash = from(scheme, b"#");
    let search = from(scheme, b"?#");
    let has_host = href[scheme..].starts_with("//");
    let start = if has_host { scheme + 2 } else { scheme };
    let end = if has_host { from(start, b"/?#") } else { start };
    let (user, password, host) = match href[start..end].find('@').map(|at| start + at) {
        None => (start..start, start..start, start),
        Some(at) => {
            let colon = href[start..at].find(':').map_or(at, |colon| start + colon);
            (start..colon, (colon + 1).min(at)..at, at + 1)
        }
    };
    let brackets = href[host..end].find(']').map_or(host, |at| host + at);
    let port = href[brackets..end].find(':').map(|at| brackets + at);
    // The two characters that keep a path from being read as a host are not of the path.
    let path = if !has_host && href[scheme..].starts_with("/.//") { scheme + 2 } else { end };
    let marked = |start: usize, end: usize| if end - start > 1 { start..end } else { start..start };
    [
        0..scheme,
        user,
        password,
        host..end,
        host..port.unwrap_or(end),
        port.map_or(end, |port| port + 1)..end,
        path..search,
        marked(search, hash),
        marked(hash, href.len()),
    ]
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opaque(text) => f.write_str(text),
            Self::Parts(parts) => parts.iter().try_for_each(|part| write!(f, "/{part}")),
        }
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.scheme)?;
        if let Some(host) = &self.host {
            f.write_str("//")?;
            if self.has_credentials() {
                f.write_str(&self.username)?;
                if !self.password.is_empty() {
                    write!(f, ":{}", self.password)?;
                }
                f.write_char('@')?;
            }
            write!(f, "{host}")?;
            if let Some(port) = self.port {
                write!(f, ":{port}")?;
            }
        } else if matches!(&self.path, Path::Parts(parts) if parts.len() > 1 && parts[0].is_empty()) {
            // Without it, the path would be read as a host.
            f.write_str("/.")?;
        }
        write!(f, "{}", self.path)?;
        if let Some(query) = &self.query {
            write!(f, "?{query}")?;
        }
        if let Some(fragment) = &self.fragment {
            write!(f, "#{fragment}")?;
        }
        Ok(())
    }
}
