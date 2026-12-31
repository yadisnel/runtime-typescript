//! The addresses of a message.

/// The longest part before the `@`, and the longest address (RFC 5321, section 4.5.3.1).
const LONGEST_LOCAL: usize = 64;
const LONGEST_ADDRESS: usize = 254;
const LONGEST_LABEL: usize = 63;

/// An address, with a name for the reader or without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The name.
    pub name: Option<String>,
    email: String,
}

impl Address {
    /// Reads `a@b.example`, `Name <a@b.example>` or `"Name, more" <a@b.example>`. `None` for an address that the format
    /// `Email` of `rt:validate` does not take, or that no server does.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (name, email) = match text.strip_suffix('>') {
            Some(rest) => {
                let (name, email) = rest.rsplit_once('<')?;
                (name.trim(), email)
            }
            None => ("", text),
        };
        if name.contains(char::is_control) || !is_email(email) {
            return None;
        }
        let name = match name.strip_prefix('"') {
            Some(quoted) => unquote(quoted)?,
            None => name.to_owned(),
        };
        Some(Self { name: (!name.is_empty()).then_some(name), email: email.to_owned() })
    }

    /// The address without the name.
    #[must_use]
    pub fn email(&self) -> &str {
        &self.email
    }

    /// Whether both are one mailbox. The domain has no capitals of its own (RFC 5321, section 2.4).
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        let local = |address: &Self| address.email.len() - address.domain().len();
        self.email.eq_ignore_ascii_case(&other.email) && self.email[..local(self)] == other.email[..local(other)]
    }

    /// The domain of the address.
    #[must_use]
    pub fn domain(&self) -> &str {
        self.email.rsplit_once('@').map_or("", |(_, domain)| domain)
    }
}

/// The text of a quoted string, from after its first quote.
fn unquote(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    loop {
        match chars.next()? {
            '"' => return chars.next().is_none().then_some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
}

fn is_email(email: &str) -> bool {
    let Some((local, domain)) = email.rsplit_once('@') else { return false };
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&byte);
    let is_atom = |atom: &str| !atom.is_empty() && atom.bytes().all(fits);
    local.len() <= LONGEST_LOCAL && email.len() <= LONGEST_ADDRESS && local.split('.').all(is_atom) && is_domain(domain)
}

/// Whether `domain` is a name of a machine. One with other letters goes in its `xn--` form.
pub(crate) fn is_domain(domain: &str) -> bool {
    let is_label = |label: &str| {
        let fits = label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        fits && !label.is_empty() && label.len() <= LONGEST_LABEL && !label.starts_with('-') && !label.ends_with('-')
    };
    domain.split('.').all(is_label)
}
