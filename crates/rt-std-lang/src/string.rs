//! The members of `String` that need the tables of Unicode. A text is WTF-8, as the strings of 004: a lone surrogate
//! passes as it is.

pub use rt_cldr::Form;
use rt_cldr::case::{self, Language};
use rt_cldr::is_normalized;

/// The bytes of a lone surrogate.
const SURROGATE_BYTES: usize = 3;

/// The code points of `text`, the lone surrogates included.
fn code_points(text: &[u8]) -> impl Iterator<Item = u32> + Clone + '_ {
    let mut left = text;
    std::iter::from_fn(move || {
        let (&first, _) = left.split_first()?;
        let (length, lead) = match first {
            0..0x80 => (1, first),
            0x80..0xE0 => (2, first & 0x1F),
            0xE0..0xF0 => (SURROGATE_BYTES, first & 0xF),
            _ => (4, first & 7),
        };
        let (point, rest) = left.split_at(length);
        left = rest;
        Some(point[1..].iter().fold(u32::from(lead), |point, byte| point << 6 | u32::from(byte & 0x3F)))
    })
}

fn encoded(points: impl IntoIterator<Item = u32>, capacity: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(capacity);
    for point in points {
        if let Some(c) = char::from_u32(point) {
            out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            let [.., high, low] = point.to_be_bytes();
            out.extend([0xE0 | high >> 4, 0x80 | (high & 0xF) << 2 | low >> 6, 0x80 | low & 0x3F]);
        }
    }
    out
}

/// The form that `normalize` takes by this name.
#[must_use]
pub fn form(name: &[u8]) -> Option<Form> {
    Some(match name {
        b"NFC" => Form::Nfc,
        b"NFD" => Form::Nfd,
        b"NFKC" => Form::Nfkc,
        b"NFKD" => Form::Nfkd,
        _ => return None,
    })
}

/// `text` in the normalization form `form`; none when it is already in it.
#[must_use]
pub fn normalize(text: &[u8], form: Form) -> Option<Vec<u8>> {
    if text.is_ascii() || is_normalized(form, code_points(text)) {
        return None;
    }
    Some(encoded(rt_cldr::normalize(form, code_points(text)), text.len()))
}

/// `text` in lower case, or in upper case with `upper`, by the rules of the language of the locale `tag`.
///
/// ```
/// assert_eq!(rt_std_lang::string::to_locale_case(b"title", "tr-TR", true), "TİTLE".as_bytes());
/// ```
#[must_use]
pub fn to_locale_case(text: &[u8], tag: &str, upper: bool) -> Vec<u8> {
    let points: Vec<u32> = code_points(text).collect();
    let language = Language::of(tag);
    encoded(if upper { case::upper(language, &points) } else { case::lower(language, &points) }, text.len())
}
