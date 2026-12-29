//! `URLPattern` (URL Pattern Standard; 021 FR-004). A pattern is read into the regular expression of each part of a URL,
//! which the program then runs.

mod constructor;
mod init;
mod parts;
mod tokens;
mod write;

use std::fmt;

use rt_regex::Regex;

use crate::url::component::{self, SPECIAL};
use crate::url::{Part, Url};
pub use init::Init;
use init::{Kind, processed};
use parts::{Options, Type};

/// A part of a URL that a pattern describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Component {
    /// The scheme, without its colon.
    Protocol,
    /// The user.
    Username,
    /// The password.
    Password,
    /// The host.
    Hostname,
    /// The port; empty when it is the one of the scheme.
    Port,
    /// The path.
    Pathname,
    /// The query, without its `?`.
    Search,
    /// The fragment, without its `#`.
    Hash,
}

impl Component {
    /// Every part, in the order in which a URL has them.
    pub const ALL: [Self; 8] = [
        Self::Protocol,
        Self::Username,
        Self::Password,
        Self::Hostname,
        Self::Port,
        Self::Pathname,
        Self::Search,
        Self::Hash,
    ];

    /// The part that a program calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        const NAMES: [&str; Component::ALL.len()] =
            ["protocol", "username", "password", "hostname", "port", "pathname", "search", "hash"];
        Self::ALL.into_iter().zip(NAMES).find_map(|(component, known)| (known == name).then_some(component))
    }

    const fn part(self) -> Part {
        match self {
            Self::Protocol => Part::Protocol,
            Self::Username => Part::Username,
            Self::Password => Part::Password,
            Self::Hostname => Part::Hostname,
            Self::Port => Part::Port,
            Self::Pathname => Part::Pathname,
            Self::Search => Part::Search,
            Self::Hash => Part::Hash,
        }
    }

    /// The text of this part in `url`.
    fn of(self, url: &Url) -> String {
        let text = url.part(self.part());
        match self {
            Self::Protocol => text.trim_end_matches(':').to_owned(),
            Self::Search | Self::Hash => text.get(1..).unwrap_or_default().to_owned(),
            _ => text,
        }
    }
}

/// Why a text is no pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid(&'static str);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Invalid {}

/// What a pattern says of a part of a URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiled {
    /// The pattern, written again.
    pub pattern: String,
    /// The regular expression, with the flag `v`, and `i` where [`Pattern::is_case_ignored`].
    pub regex: String,
    /// The name of each group of the regular expression.
    pub names: Vec<String>,
    /// Whether the pattern has a regular expression of its own.
    pub has_regexp_groups: bool,
}

/// The parts of a URL as a program gives them, or a text for all.
#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    /// A text, and the URL from which it is read.
    Text(&'a str, Option<&'a str>),
    /// The parts.
    Init(&'a Init),
}

/// Whether the letters of a part match in both cases when the program asks for it.
#[must_use]
pub fn is_case_ignored(component: Component) -> bool {
    component >= Component::Pathname
}

fn compiled(pattern: &str, canonical: parts::Canonical, options: Options) -> Result<Compiled, Invalid> {
    let list = parts::parse(pattern, options, canonical)?;
    let (regex, names) = write::regex(&list, options);
    let has_regexp_groups = list.iter().any(|part| part.kind == Type::Regexp);
    if has_regexp_groups && regex_of(&regex).is_none() {
        return Err(Invalid("A group of the pattern is no regular expression"));
    }
    Ok(Compiled { pattern: write::pattern(&list, options), regex, names, has_regexp_groups })
}

fn regex_of(regex: &str) -> Option<Regex> {
    Regex::with_flags(regex, "v").ok()
}

/// Whether a pattern of the scheme matches one of the special schemes.
fn matches_special(protocol: &Compiled) -> bool {
    regex_of(&protocol.regex).is_some_and(|regex| SPECIAL.iter().any(|scheme| regex.find(scheme).is_some()))
}

fn protocol_of(pattern: &str) -> Result<Compiled, Invalid> {
    compiled(pattern, component::protocol, Options::DEFAULT)
}

fn is_ipv6(pattern: &str) -> bool {
    ["[", "{[", "\\["].iter().any(|start| pattern.starts_with(start)) && pattern.chars().nth(1).is_some()
}

/// Reads a pattern into those of the parts, in the order of [`Component::ALL`].
///
/// # Errors
///
/// When it is not a pattern.
pub fn compile(input: Input<'_>) -> Result<Vec<Compiled>, Invalid> {
    let init = match input {
        Input::Text(text, base) => {
            let mut init = constructor::parse(text)?;
            if base.is_none() && init.get(Component::Protocol).is_none() {
                return Err(Invalid("The pattern has no scheme and there is no base URL"));
            }
            init.base = base.map(str::to_owned);
            init
        }
        Input::Init(init) => init.clone(),
    };
    let mut init = processed(&init, Kind::Pattern)?;
    let is_default = {
        let text = |component| init.get(component).unwrap_or_default();
        component::is_default_port(text(Component::Protocol), text(Component::Port))
    };
    if is_default {
        init.set(Component::Port, String::new());
    }
    let mut made: Vec<Compiled> = Vec::with_capacity(Component::ALL.len());
    for part in Component::ALL {
        let pattern = init.get(part).unwrap_or("*");
        let is_special = part == Component::Pathname && made.first().is_some_and(matches_special);
        let (canonical, options): (parts::Canonical, _) = match part {
            Component::Protocol => (component::protocol, Options::DEFAULT),
            Component::Username | Component::Password => (|text| Some(component::userinfo(text)), Options::DEFAULT),
            Component::Hostname if is_ipv6(pattern) => (component::ipv6_hostname, Options::HOSTNAME),
            Component::Hostname => (component::hostname, Options::HOSTNAME),
            Component::Port => (component::port, Options::DEFAULT),
            Component::Pathname if is_special => (component::pathname, Options::PATHNAME),
            Component::Pathname => (component::opaque_pathname, Options::DEFAULT),
            Component::Search => (component::search, Options::DEFAULT),
            Component::Hash => (component::hash, Options::DEFAULT),
        };
        made.push(compiled(pattern, canonical, options)?);
    }
    Ok(made)
}

/// The text of each part of `input`, in the order of [`Component::ALL`], for the regular expressions of a pattern.
/// Nothing when it is no URL.
#[must_use]
pub fn texts(input: Input<'_>) -> Option<Vec<String>> {
    match input {
        Input::Text(text, base) => {
            let base = match base {
                Some(base) => Some(Url::parse(base, None)?),
                None => None,
            };
            let url = Url::parse(text, base.as_ref())?;
            Some(Component::ALL.map(|component| component.of(&url)).to_vec())
        }
        Input::Init(init) => {
            let init = processed(init, Kind::Url).ok()?;
            Some(Component::ALL.map(|component| init.get(component).unwrap_or_default().to_owned()).to_vec())
        }
    }
}
