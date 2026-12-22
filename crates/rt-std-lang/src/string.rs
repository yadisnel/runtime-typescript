//! The members of `String` that need the tables of Unicode. A text is WTF-8, as the strings of 004: a lone surrogate
//! passes as it is.

pub use rt_cldr::Form;
use rt_cldr::case::{self, Language};
use rt_cldr::is_normalized;

use crate::wtf8::{code_points, from_points};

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
    Some(from_points(rt_cldr::normalize(form, code_points(text)), text.len()))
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
    from_points(if upper { case::upper(language, &points) } else { case::lower(language, &points) }, text.len())
}
