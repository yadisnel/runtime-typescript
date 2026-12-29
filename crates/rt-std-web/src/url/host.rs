//! Hosts (URL Standard, section 3): domains, addresses and what a scheme that is not special has in their place.

use std::fmt;

use super::encode::{CONTROL, decoded, encoded};
use crate::idna;

/// The host of a URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    /// A domain, in ASCII and lower case.
    Domain(String),
    /// An IPv4 address.
    Ipv4(u32),
    /// An IPv6 address.
    Ipv6([u16; 8]),
    /// The host of a URL whose scheme is not special, percent-encoded.
    Opaque(String),
    /// No characters: `file:///`.
    Empty,
}

/// No character that ends or divides the parts of a URL can be in a host.
fn is_forbidden(c: char) -> bool {
    matches!(
        c,
        '\0' | '\t' | '\n' | '\r' | ' ' | '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '|'
    )
}

fn is_forbidden_in_domain(c: char) -> bool {
    is_forbidden(c) || c.is_ascii_control() || c == '%'
}

impl Host {
    /// Reads the host `text` of a URL whose scheme is special or not.
    pub(super) fn parse(text: &str, is_special: bool) -> Option<Self> {
        if let Some(rest) = text.strip_prefix('[') {
            return ipv6(rest.strip_suffix(']')?).map(Self::Ipv6);
        }
        if !is_special {
            let is_right = !text.contains(is_forbidden);
            return is_right.then(|| if text.is_empty() { Self::Empty } else { Self::Opaque(encoded(text, CONTROL)) });
        }
        let bytes = decoded(text.as_bytes());
        let text = String::from_utf8_lossy(&bytes);
        // The standard reads no label of a domain that is already in ASCII, not even one that decodes to nothing.
        let domain = if text.is_ascii() { text.to_ascii_lowercase() } else { idna::to_ascii(&text)? };
        if domain.is_empty() || domain.contains(is_forbidden_in_domain) {
            return None;
        }
        if ends_in_number(&domain) { ipv4(&domain).map(Self::Ipv4) } else { Some(Self::Domain(domain)) }
    }
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(text) | Self::Opaque(text) => f.write_str(text),
            Self::Ipv4(address) => {
                let bytes = address.to_be_bytes().map(|byte| byte.to_string());
                f.write_str(&bytes.join("."))
            }
            Self::Ipv6(pieces) => write_ipv6(pieces, f),
            Self::Empty => Ok(()),
        }
    }
}

/// The parts of a domain, without the empty one after a last point.
fn parts(domain: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.len() > 1 && parts.last().is_some_and(|last| last.is_empty()) {
        parts.pop();
    }
    parts
}

fn ends_in_number(domain: &str) -> bool {
    parts(domain).last().is_some_and(|last| {
        (!last.is_empty() && last.bytes().all(|byte| byte.is_ascii_digit())) || ipv4_number(last).is_some()
    })
}

/// A number of an IPv4 address: decimal, octal after `0` or hexadecimal after `0x`. One that is too big stays so.
fn ipv4_number(text: &str) -> Option<u64> {
    let hexadecimal = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    let (digits, radix) = match hexadecimal {
        Some(rest) => (rest, 16),
        None if text.len() > 1 && text.starts_with('0') => (&text[1..], 8),
        None if text.is_empty() => return None,
        None => (text, 10),
    };
    digits.chars().try_fold(0u64, |number, c| {
        Some(number.saturating_mul(u64::from(radix)).saturating_add(u64::from(c.to_digit(radix)?)))
    })
}

fn ipv4(domain: &str) -> Option<u32> {
    let numbers = parts(domain).into_iter().map(ipv4_number).collect::<Option<Vec<u64>>>()?;
    let (last, first) = numbers.split_last()?;
    if first.len() > 3
        || first.iter().any(|number| *number > 255)
        || *last >= 256u64.pow(4 - u32::try_from(first.len()).ok()?)
    {
        return None;
    }
    let shifts = [24, 16, 8];
    let high = first.iter().zip(shifts).fold(0, |address, (number, shift)| address | number << shift);
    u32::try_from(high | last).ok()
}

/// The pieces of the address `text`, which has no brackets.
fn ipv6(text: &str) -> Option<[u16; 8]> {
    let (before, after) = match text.split_once("::") {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    };
    let pieces = |text: &str| if text.is_empty() { Some(Vec::new()) } else { ipv6_pieces(text) };
    let first = pieces(before)?;
    let Some(after) = after else { return first.try_into().ok() };
    // An IPv4 address is only at the end.
    if before.contains('.') {
        return None;
    }
    let last = pieces(after)?;
    let missing = 8usize.checked_sub(first.len() + last.len()).filter(|missing| *missing > 0)?;
    let mut all = first;
    all.extend(std::iter::repeat_n(0, missing));
    all.extend(last);
    all.try_into().ok()
}

/// The pieces that colons divide. The last one may be an IPv4 address, which makes two.
fn ipv6_pieces(text: &str) -> Option<Vec<u16>> {
    let mut out = Vec::with_capacity(8);
    let parts: Vec<&str> = text.split(':').collect();
    let (last, first) = parts.split_last()?;
    for part in first {
        out.push(ipv6_piece(part)?);
    }
    if last.contains('.') {
        let bytes = last.split('.').map(ipv4_byte).collect::<Option<Vec<u8>>>()?;
        let [a, b, c, d] = bytes.try_into().ok()?;
        out.extend([u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])]);
    } else {
        out.push(ipv6_piece(last)?);
    }
    Some(out)
}

fn ipv6_piece(text: &str) -> Option<u16> {
    let is_right = (1..=4).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_right.then(|| u16::from_str_radix(text, 16).ok()).flatten()
}

/// A number of the IPv4 address in an IPv6 one, which has no zero before it.
fn ipv4_byte(text: &str) -> Option<u8> {
    let is_right = text.bytes().all(|byte| byte.is_ascii_digit()) && (text.len() == 1 || !text.starts_with('0'));
    is_right.then(|| text.parse().ok()).flatten()
}

/// The first of the longest runs of zeros, when it has more than one.
fn longest_zeros(pieces: &[u16; 8]) -> std::ops::Range<usize> {
    let mut longest = 0..0;
    let mut at = 0;
    while at < pieces.len() {
        let len = pieces[at..].iter().take_while(|piece| **piece == 0).count();
        if len > longest.len() {
            longest = at..at + len;
        }
        at += len.max(1);
    }
    if longest.len() > 1 { longest } else { 0..0 }
}

fn write_ipv6(pieces: &[u16; 8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let zeros = longest_zeros(pieces);
    let joined = |pieces: &[u16]| pieces.iter().map(|piece| format!("{piece:x}")).collect::<Vec<_>>().join(":");
    if zeros.is_empty() {
        return write!(f, "[{}]", joined(pieces));
    }
    write!(f, "[{}::{}]", joined(&pieces[..zeros.start]), joined(&pieces[zeros.end..]))
}
