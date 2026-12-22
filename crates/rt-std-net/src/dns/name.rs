//! Names of the DNS (RFC 1035, section 3.1).

use std::fmt;
use std::hash::{Hash, Hasher};

/// The longest name, with the length of each label and the root.
const LONGEST: usize = 255;
/// The longest label.
const LONGEST_LABEL: usize = 63;

/// A complete name, as its labels go in a message. Two names are equal when they only differ in the case of ASCII letters.
#[derive(Clone, Debug)]
pub struct Name(Vec<u8>);

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        // A length is at most 63, which is no letter.
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Name {}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_ascii_lowercase().hash(state);
    }
}

impl Name {
    /// The name in `text`, with or without the final dot. Nothing when a label is empty or too long, when the name is too
    /// long, or when it has a space, a control character or one outside ASCII: those need their `xn--` form.
    #[must_use]
    pub fn parse(text: &str) -> Option<Name> {
        if text == "." {
            return Some(Name(vec![0]));
        }
        let mut wire = Vec::with_capacity(text.len() + 2);
        for label in text.strip_suffix('.').unwrap_or(text).split('.') {
            if label.is_empty() || label.len() > LONGEST_LABEL || !label.bytes().all(|b| b.is_ascii_graphic()) {
                return None;
            }
            wire.push(u8::try_from(label.len()).ok()?);
            wire.extend_from_slice(label.as_bytes());
        }
        wire.push(0);
        (wire.len() <= LONGEST).then_some(Name(wire))
    }

    /// The bytes of the name in a message.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// This name with `domain` after it, or nothing when that is too long.
    pub(crate) fn inside(&self, domain: &Name) -> Option<Name> {
        let wire = [&self.0[..self.0.len() - 1], &domain.0].concat();
        (wire.len() <= LONGEST).then_some(Name(wire))
    }

    /// Whether it is `localhost` or a name under it.
    pub(crate) fn is_local(&self) -> bool {
        let mut rest = self.0.as_slice();
        while let Some((&length, after)) = rest.split_first().filter(|(length, _)| **length > 0) {
            if rest.eq_ignore_ascii_case(b"\x09localhost\0") {
                return true;
            }
            rest = &after[usize::from(length)..];
        }
        false
    }

    /// Reads the name at `at` of `message` and returns it with the place after it. A pointer has to go backwards, so
    /// reading ends.
    pub(crate) fn read(message: &[u8], at: usize) -> Option<(Name, usize)> {
        let (mut wire, mut at, mut after) = (Vec::new(), at, None);
        let mut limit = at;
        loop {
            let length = *message.get(at)?;
            match length >> 6 {
                0 => {
                    let end = at + 1 + usize::from(length);
                    wire.extend_from_slice(message.get(at..end)?);
                    if wire.len() > LONGEST {
                        return None;
                    }
                    if length == 0 {
                        return Some((Name(wire), after.unwrap_or(end)));
                    }
                    at = end;
                }
                3 => {
                    let low = *message.get(at + 1)?;
                    let place = usize::from(u16::from_be_bytes([length & 0x3f, low]));
                    if place >= limit {
                        return None;
                    }
                    after = after.or(Some(at + 2));
                    (at, limit) = (place, place);
                }
                _ => return None,
            }
        }
    }
}

/// The text of the name without the final dot. A dot or a backslash inside a label has a backslash before it, and a byte
/// that is not visible ASCII is a backslash and three digits (RFC 4343).
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = self.0.as_slice();
        let mut first = true;
        while let Some((&length, after)) = rest.split_first().filter(|(length, _)| **length > 0) {
            let (label, next) = after.split_at(usize::from(length));
            if !first {
                f.write_str(".")?;
            }
            for &byte in label {
                match byte {
                    b'.' | b'\\' => write!(f, "\\{}", char::from(byte))?,
                    _ if byte.is_ascii_graphic() => write!(f, "{}", char::from(byte))?,
                    _ => write!(f, "\\{byte:03}")?,
                }
            }
            (rest, first) = (next, false);
        }
        if first { f.write_str(".") } else { Ok(()) }
    }
}
