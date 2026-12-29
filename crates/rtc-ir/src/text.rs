//! The strings of the IR: WTF-8, as the strings of rt (D-018), so a literal can hold a lone surrogate.

use std::fmt::Write as _;

/// The code points of UTF-16 surrogates.
const HIGH: std::ops::RangeInclusive<u32> = 0xD800..=0xDBFF;
const LOW: std::ops::RangeInclusive<u32> = 0xDC00..=0xDFFF;

/// A string constant, stored as WTF-8: UTF-8 where a surrogate without its pair is encoded in three bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Wtf8(Vec<u8>);

impl From<&str> for Wtf8 {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().to_vec())
    }
}

impl FromIterator<u32> for Wtf8 {
    /// The string of these code points; a high surrogate followed by a low one becomes the character they encode, and
    /// a number that is not a code point becomes U+FFFD.
    fn from_iter<I: IntoIterator<Item = u32>>(points: I) -> Self {
        let mut out = Self::default();
        let mut high = None;
        for point in points {
            if let Some(h) = high.take() {
                if LOW.contains(&point) {
                    out.push(0x1_0000_u32 + ((h - HIGH.start()) << 10) + (point - LOW.start()));
                    continue;
                }
                out.push(h);
            }
            if HIGH.contains(&point) {
                high = Some(point);
            } else {
                out.push(point);
            }
        }
        if let Some(h) = high {
            out.push(h);
        }
        out
    }
}

impl Wtf8 {
    fn push(&mut self, point: u32) {
        if HIGH.contains(&point) || LOW.contains(&point) {
            // The three bytes of a code point between U+0800 and U+FFFF.
            let bytes = [0xE0 | (point >> 12), 0x80 | ((point >> 6) & 0x3F), 0x80 | (point & 0x3F)];
            self.0.extend(bytes.iter().flat_map(|b| u8::try_from(*b)));
        } else {
            let c = char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER);
            self.0.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }

    /// The text of `bytes`, which are those of a string of the runtime.
    #[must_use]
    pub const fn of_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The code points, lone surrogates included.
    #[must_use]
    pub fn code_points(&self) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for &byte in &self.0 {
            let byte = u32::from(byte);
            match (byte, out.last_mut()) {
                (0x80..=0xBF, Some(last)) => *last = (*last << 6) | (byte & 0x3F),
                (0xC0..=0xDF, _) => out.push(byte & 0x1F),
                (0xE0..=0xEF, _) => out.push(byte & 0x0F),
                (0xF0.., _) => out.push(byte & 0x07),
                _ => out.push(byte),
            }
        }
        out
    }
}

/// `points` between double quotes, with the escapes of the text format.
#[must_use]
pub fn quote(points: impl IntoIterator<Item = u32>) -> String {
    let mut out = String::from('"');
    for point in points {
        match char::from_u32(point) {
            Some('"') => out.push_str("\\\""),
            Some('\\') => out.push_str("\\\\"),
            Some('\n') => out.push_str("\\n"),
            Some('\r') => out.push_str("\\r"),
            Some('\t') => out.push_str("\\t"),
            Some(c) if !c.is_control() => out.push(c),
            _ => {
                let _ = write!(out, "\\u{{{point:x}}}");
            }
        }
    }
    out.push('"');
    out
}

/// The two hexadecimal digits of each byte.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The bytes that [`hex`] writes as `digits`; none when they are not that.
#[must_use]
pub fn unhex(digits: &[u8]) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16).and_then(|digit| u8::try_from(digit).ok());
    let (pairs, []) = digits.as_chunks::<2>() else { return None };
    pairs.iter().map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?)).collect()
}

/// Whether `c` can be in a name written without quotes.
#[must_use]
pub fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_$./-+@#".contains(c)
}

/// `name` as the text format writes it: between quotes when it has other characters than those of
/// [`is_name_char`], or starts as a number or an arrow would.
#[must_use]
pub fn name(name: &str) -> String {
    let bare = name.chars().all(is_name_char) && !name.is_empty() && !name.starts_with(['-', '+', '@']);
    if bare { name.to_owned() } else { quote(name.chars().map(u32::from)) }
}

#[cfg(test)]
mod tests {
    use super::{Wtf8, name, quote};

    #[test]
    fn surrogates_pair_up_and_lone_ones_stay() {
        let pair: Wtf8 = [0x61, 0xD83D, 0xDE00].into_iter().collect();
        assert_eq!(pair.as_bytes(), "a😀".as_bytes());
        assert_eq!(pair, Wtf8::from("a😀"));
        let lone: Wtf8 = [0xD83D, 0x62, 0xDE00, 0xD83D].into_iter().collect();
        assert_eq!(lone.as_bytes(), b"\xED\xA0\xBDb\xED\xB8\x80\xED\xA0\xBD");
        assert_eq!(lone.code_points(), [0xD83D, 0x62, 0xDE00, 0xD83D]);
        assert_eq!(Wtf8::from("ñ｡😀z").code_points(), [0xF1, 0xFF61, 0x1_F600, 0x7A]);
    }

    #[test]
    fn a_number_beyond_unicode_becomes_the_replacement_character() {
        assert_eq!([0x11_0000].into_iter().collect::<Wtf8>(), Wtf8::from("\u{FFFD}"));
    }

    #[test]
    fn quotes_escape_what_the_format_cannot_hold() {
        assert_eq!(quote([0x22, 0x5C, 0x0A, 0x0D, 0x09, 0, 0xD800, 0xE9]), r#""\"\\\n\r\t\u{0}\u{d800}é""#);
    }

    #[test]
    fn names_are_bare_when_they_can_be() {
        assert_eq!(name("src/a-b.ts#f$1"), "src/a-b.ts#f$1");
        assert_eq!(name(""), "\"\"");
        assert_eq!(name("a b"), "\"a b\"");
        assert_eq!(name("-a"), "\"-a\"");
        assert_eq!(name("[Symbol.iterator]"), "\"[Symbol.iterator]\"");
    }
}
