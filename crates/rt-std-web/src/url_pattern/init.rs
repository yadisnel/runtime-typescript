//! The parts that a program gives, with those that come from a base URL (URL Pattern Standard, section 3.2).

use super::{Component, Invalid};
use crate::url::Url;
use crate::url::component;

/// The parts of a pattern or of a URL. A part that is not given is not an empty one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Init {
    parts: [Option<String>; Component::ALL.len()],
    /// The URL from which the parts that are not given come.
    pub base: Option<String>,
}

impl Init {
    /// The text of a part.
    #[must_use]
    pub fn get(&self, component: Component) -> Option<&str> {
        self.parts[component as usize].as_deref()
    }

    /// Gives a part.
    pub fn set(&mut self, component: Component, text: String) {
        self.parts[component as usize] = Some(text);
    }

    fn has_any(&self, components: &[Component]) -> bool {
        components.iter().any(|component| self.get(*component).is_some())
    }
}

/// What the parts are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Pattern,
    Url,
}

impl Kind {
    /// A text of the base URL.
    fn of_base(self, text: String) -> String {
        if self == Self::Url {
            return text;
        }
        let mut out = String::new();
        super::write::push_text(&mut out, &text);
        out
    }

    fn is_absolute(self, path: &str) -> bool {
        path.starts_with('/') || (self == Self::Pattern && (path.starts_with("\\/") || path.starts_with("{/")))
    }
}

/// The parts without which `component` comes from the base URL: those that are more general, and itself.
fn general(component: Component) -> &'static [Component] {
    use Component::{Hash, Hostname, Password, Pathname, Port, Protocol, Search, Username};
    match component {
        Protocol => &[Protocol],
        Username => &[Protocol, Hostname, Port, Username],
        Password => &[Protocol, Hostname, Port, Username, Password],
        Hostname => &[Protocol, Hostname],
        Port => &[Protocol, Hostname, Port],
        Pathname => &[Protocol, Hostname, Port, Pathname],
        Search => &[Protocol, Hostname, Port, Pathname, Search],
        Hash => &[Protocol, Hostname, Port, Pathname, Search, Hash],
    }
}

/// The path of a part that is not absolute, from that of the base URL.
fn joined(path: &str, base: Option<&Url>, kind: Kind) -> String {
    let Some(base) = base.filter(|base| !base.has_opaque_path() && !kind.is_absolute(path)) else {
        return path.to_owned();
    };
    let folder = kind.of_base(Component::Pathname.of(base));
    let end = folder.rfind('/').map_or(0, |slash| slash + 1);
    format!("{}{path}", &folder[..end])
}

/// The parts with those of the base URL, each as a URL would have it when they are of one.
pub(super) fn processed(init: &Init, kind: Kind) -> Result<Init, Invalid> {
    let mut made = Init::default();
    let base = match &init.base {
        Some(base) => Some(Url::parse(base, None).ok_or(Invalid("The base URL is not valid"))?),
        None => None,
    };
    for part in Component::ALL {
        if kind == Kind::Url {
            made.set(part, String::new());
        }
        let is_user = matches!(part, Component::Username | Component::Password);
        if let Some(base) = &base
            && !init.has_any(general(part))
            && !(is_user && kind == Kind::Pattern)
        {
            made.set(part, kind.of_base(part.of(base)));
        }
        let Some(given) = init.get(part) else { continue };
        let given = match part {
            Component::Protocol => given.strip_suffix(':').unwrap_or(given).to_owned(),
            Component::Pathname => joined(given, base.as_ref(), kind),
            Component::Search => given.strip_prefix('?').unwrap_or(given).to_owned(),
            Component::Hash => given.strip_prefix('#').unwrap_or(given).to_owned(),
            _ => given.to_owned(),
        };
        let text = if kind == Kind::Pattern {
            given
        } else {
            canonical(part, &given, made.get(Component::Protocol).unwrap_or_default())
                .ok_or(Invalid("A part of the URL is not valid"))?
        };
        made.set(part, text);
    }
    Ok(made)
}

/// A part as a URL with the scheme `protocol` has it.
fn canonical(part: Component, text: &str, protocol: &str) -> Option<String> {
    match part {
        Component::Protocol => component::protocol(text),
        Component::Username | Component::Password => Some(component::userinfo(text)),
        Component::Hostname => component::hostname(text),
        Component::Port => component::port_of(text, protocol),
        Component::Pathname if protocol.is_empty() || component::is_special(protocol) => component::pathname(text),
        Component::Pathname => component::opaque_pathname(text),
        Component::Search => component::search(text),
        Component::Hash => component::hash(text),
    }
}
