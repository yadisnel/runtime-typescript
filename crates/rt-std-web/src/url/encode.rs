//! Percent-encoding (URL Standard, section 1.3), with the sets of the characters that each part of a URL encodes.

/// The characters that a part of a URL encodes, besides those that are not ASCII and the controls, which all do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Set(&'static [u8]);

pub(crate) const CONTROL: Set = Set(b"");
pub(crate) const FRAGMENT: Set = Set(b" \"<>`");
pub(crate) const QUERY: Set = Set(b" \"#<>");
pub(crate) const SPECIAL_QUERY: Set = Set(b" \"#<>'");
pub(crate) const PATH: Set = Set(b" \"#<>?^`{}");
pub(crate) const USERINFO: Set = Set(b" \"#<>?^`{}/:;=@[\\]|");

impl Set {
    fn has(self, byte: u8) -> bool {
        !(0x20..0x7f).contains(&byte) || self.0.contains(&byte)
    }
}

/// Adds `c` to `out`, encoded when it is in `set`.
pub(crate) fn push(out: &mut String, c: char, set: Set) {
    if c.is_ascii() && !set.has(c as u8) {
        out.push(c);
        return;
    }
    for byte in c.encode_utf8(&mut [0; 4]).bytes() {
        push_byte(out, byte);
    }
}

fn push_byte(out: &mut String, byte: u8) {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(char::from(DIGITS[usize::from(byte >> 4)]));
    out.push(char::from(DIGITS[usize::from(byte & 15)]));
}

/// `text` with the characters of `set` encoded.
pub(crate) fn encoded(text: &str, set: Set) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        push(&mut out, c, set);
        out
    })
}

/// The bytes that `text` encodes: a `%` without two digits after it is itself.
pub(crate) fn decoded(text: &[u8]) -> Vec<u8> {
    let digit = |byte: Option<&u8>| char::from(*byte?).to_digit(16).and_then(|digit| u8::try_from(digit).ok());
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        let pair = (byte == b'%').then(|| Some(digit(text.get(at + 1))? << 4 | digit(text.get(at + 2))?)).flatten();
        out.push(pair.unwrap_or(byte));
        at += if pair.is_some() { 3 } else { 1 };
    }
    out
}

/// The names and the values of `application/x-www-form-urlencoded` (URL Standard, section 5.1).
#[must_use]
pub fn form_pairs(text: &str) -> Vec<(String, String)> {
    let read = |part: &str| {
        let spaced: Vec<u8> = part.bytes().map(|byte| if byte == b'+' { b' ' } else { byte }).collect();
        String::from_utf8_lossy(&decoded(&spaced)).into_owned()
    };
    let parts = text.split('&').filter(|part| !part.is_empty());
    parts
        .map(|part| part.split_once('=').unwrap_or((part, "")))
        .map(|(name, value)| (read(name), read(value)))
        .collect()
}

/// The text of `application/x-www-form-urlencoded` (URL Standard, section 5.2) of some names and values.
#[must_use]
pub fn form_text<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut out = String::new();
    for (name, value) in pairs {
        if !out.is_empty() {
            out.push('&');
        }
        push_form(&mut out, name);
        out.push('=');
        push_form(&mut out, value);
    }
    out
}

fn push_form(out: &mut String, text: &str) {
    for byte in text.bytes() {
        match byte {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' => out.push(char::from(byte)),
            _ if byte.is_ascii_alphanumeric() => out.push(char::from(byte)),
            _ => push_byte(out, byte),
        }
    }
}
