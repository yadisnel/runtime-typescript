//! Name constraints (RFC 5280, 4.2.1.10 and 6.1.4 (g)): the subtrees the CAs of a path permit and exclude, and the
//! comparison of each form of name with them.
//!
//! A name of a constrained form that cannot be compared with the constraint is refused, whether the subtree is
//! permitted or excluded: letting it through would leave the constraint without effect.

use crate::Error;
use crate::cert::Certificate;
use crate::ext::GeneralName;
use crate::oid;

/// Most comparisons of a name with a subtree for one path.
const MAX_COMPARISONS: usize = 250_000;

/// Accumulated name constraints: every permitted set must allow a name, no excluded subtree may
/// contain it.
#[derive(Default)]
pub(crate) struct Constraints {
    permitted: Vec<Vec<GeneralName>>,
    excluded: Vec<GeneralName>,
    /// How many subtrees both lists hold.
    subtrees: usize,
    comparisons: usize,
}

impl Constraints {
    /// Adds the subtrees of the CA `c`.
    pub(crate) fn add(&mut self, c: &Certificate) {
        let Some(nc) = &c.name_constraints else { return };
        if let Some(p) = &nc.permitted {
            self.subtrees += p.len();
            self.permitted.push(p.clone());
        }
        self.subtrees += nc.excluded.len();
        self.excluded.extend(nc.excluded.iter().cloned());
    }

    /// Permits only the DNS names inside `subtrees`, unless there are none.
    pub(crate) fn permit_dns(&mut self, subtrees: &[String]) {
        if !subtrees.is_empty() {
            self.subtrees += subtrees.len();
            self.permitted.push(subtrees.iter().cloned().map(GeneralName::Dns).collect());
        }
    }

    fn check(&mut self, name: &GeneralName) -> Result<(), Error> {
        self.comparisons = self.comparisons.saturating_add(self.subtrees);
        if self.comparisons > MAX_COMPARISONS {
            return Err(Error::TooMuchWork);
        }
        let mut excluded = self.excluded.iter().filter(|c| same_form(c, name));
        if excluded.any(|c| touches(name, c) != Some(false)) {
            return Err(Error::NameConstraints);
        }
        for set in &self.permitted {
            let mut relevant = set.iter().filter(|c| same_form(c, name)).peekable();
            if relevant.peek().is_some() && !relevant.any(|c| within(name, c) == Some(true)) {
                return Err(Error::NameConstraints);
            }
        }
        Ok(())
    }

    /// Checks the subject and the alternative names of `c`.
    ///
    /// # Errors
    ///
    /// [`Error::NameConstraints`] for a name the constraints do not allow, and [`Error::TooMuchWork`] past
    /// [`MAX_COMPARISONS`].
    pub(crate) fn check_cert(&mut self, c: &Certificate) -> Result<(), Error> {
        if self.subtrees == 0 {
            return Ok(());
        }
        if !c.subject.is_empty() {
            self.check(&GeneralName::Directory(c.subject.clone()))?;
        }
        if !c.subject_alt_names.iter().any(|g| matches!(g, GeneralName::Email(_))) {
            let attributes = c.subject.rdns().iter().flatten();
            for email in attributes.filter(|a| a.oid == oid::EMAIL_ADDRESS) {
                // One that is no text has no host, so no constraint on addresses lets it through.
                self.check(&GeneralName::Email(email.text().unwrap_or_default()))?;
            }
        }
        c.subject_alt_names.iter().try_for_each(|g| self.check(g))
    }
}

fn same_form(a: &GeneralName, b: &GeneralName) -> bool {
    match (a, b) {
        (GeneralName::Other(x, _), GeneralName::Other(y, _)) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// Whether `name` stands for some name inside the subtree `constraint`, or `None` when they cannot be compared.
fn touches(name: &GeneralName, constraint: &GeneralName) -> Option<bool> {
    if let (GeneralName::Dns(n), GeneralName::Dns(c)) = (name, constraint)
        && let Some(base) = n.strip_prefix("*.")
    {
        // The wildcard is any one label, so it reaches a host one label below its base.
        let host = c.trim_end_matches('.');
        let covered = host.split_once('.').is_some_and(|(label, parent)| {
            !label.is_empty() && parent.eq_ignore_ascii_case(base.trim_end_matches('.'))
        });
        return Some(covered || dns_within(n, c));
    }
    within(name, constraint)
}

/// Whether the whole of `name` is inside the subtree `constraint`, or `None` when they cannot be compared.
fn within(name: &GeneralName, constraint: &GeneralName) -> Option<bool> {
    match (name, constraint) {
        (GeneralName::Dns(n), GeneralName::Dns(c)) => Some(dns_within(n, c)),
        (GeneralName::Email(n), GeneralName::Email(c)) => email_within(n, c),
        (GeneralName::Uri(n), GeneralName::Uri(c)) => {
            let host = uri_host(n).filter(|h| crate::ip::parse(h).is_none())?;
            Some(host_within(host, c))
        }
        (GeneralName::Directory(n), GeneralName::Directory(c)) => n.compare_start(c),
        (GeneralName::Ip(n), GeneralName::Ip(c)) => Some(
            c.len() == 2 * n.len()
                && n.iter().zip(&c[..n.len()]).zip(&c[n.len()..]).all(|((a, b), m)| a & m == b & m),
        ),
        // otherName, x400Address, ediPartyName and registeredID.
        _ => None,
    }
}

/// Whether `name` is `suffix` or ends in it after a dot, without regard to case.
fn ends_with_labels(name: &str, suffix: &str) -> bool {
    let (name, suffix) = (name.as_bytes(), suffix.as_bytes());
    let Some(at) = name.len().checked_sub(suffix.len()) else { return false };
    name[at..].eq_ignore_ascii_case(suffix) && (at == 0 || name[at - 1] == b'.')
}

fn dns_within(name: &str, constraint: &str) -> bool {
    let name = name.trim_end_matches('.');
    let c = constraint.trim_end_matches('.');
    match c.strip_prefix('.') {
        // Only names below it.
        Some(parent) => name.len() > c.len() && ends_with_labels(name, parent),
        None => c.is_empty() || ends_with_labels(name, c),
    }
}

/// The host of an address or a URI: a constraint with a leading dot covers the hosts below it, and any other only that
/// host. The empty constraint covers every host.
fn host_within(host: &str, constraint: &str) -> bool {
    let host = host.trim_end_matches('.');
    match constraint.strip_prefix('.') {
        Some(parent) => host.len() > constraint.len() && ends_with_labels(host, parent),
        None => constraint.is_empty() || host.eq_ignore_ascii_case(constraint),
    }
}

fn email_within(name: &str, constraint: &str) -> Option<bool> {
    let (local, host) = name.rsplit_once('@')?;
    Some(match constraint.rsplit_once('@') {
        Some((cl, ch)) => local == cl && host.eq_ignore_ascii_case(ch),
        None => host_within(host, constraint),
    })
}

fn uri_host(uri: &str) -> Option<&str> {
    let rest = uri.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => host.split(':').next()?,
    };
    (!host.is_empty()).then_some(host)
}
