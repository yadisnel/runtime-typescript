//! The classes of characters of `CommonMark`, the references to characters and the addresses.

use std::fmt::Write as _;
use std::sync::LazyLock;

use rt_regex::Regex;
use rt_std_text::html::unescape;

/// The longest name of a character, without its `&` and its `;`.
const MAX_NAME: usize = 32;
/// The most digits of the number of a character.
const MAX_DECIMAL: usize = 7;
const MAX_HEXADECIMAL: usize = 6;

/// The punctuation and the symbols of Unicode.
static PUNCTUATION: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::with_flags(r"^[\p{P}\p{S}]$", "u").ok());

/// Its punctuation alone, which a domain does not have.
static MARKS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::with_flags(r"^\p{P}$", "u").ok());

pub(crate) fn is_punctuation(c: char) -> bool {
    is_of(&PUNCTUATION, c)
}

/// Whether a domain cannot have the character: an emoji may be in one.
pub(crate) fn is_mark(c: char) -> bool {
    is_of(&MARKS, c)
}

fn is_of(class: &LazyLock<Option<Regex>>, c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_punctuation();
    }
    let mut buffer = [0; 4];
    class.as_ref().is_some_and(|class| class.find(c.encode_utf8(&mut buffer)).is_some())
}

/// The spaces of Unicode, with the tab and the ends of a line.
pub(crate) fn is_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{c}' | '\r')
        || (c.is_whitespace() && !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}'))
}

/// The character that the start of `text`, after an `&`, asks for, and the bytes that it takes.
pub(crate) fn reference(text: &str) -> Option<(String, usize)> {
    let end = text.bytes().take(MAX_NAME + 1).position(|byte| byte == b';')?;
    let name = &text[..end];
    if let Some(number) = name.strip_prefix('#') {
        return Some((of_number(number)?.to_string(), end + 1));
    }
    let is_name =
        name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric());
    let whole = is_name.then(|| format!("&{name};"))?;
    let given = String::from_utf8(unescape(whole.as_bytes())).ok()?;
    // HTML also takes the start of a name, and leaves the rest.
    (given == ";" || !given.ends_with(';')).then_some((given, end + 1))
}

fn of_number(number: &str) -> Option<char> {
    let (digits, radix, most) = match number.strip_prefix(['x', 'X']) {
        Some(digits) => (digits, 16, MAX_HEXADECIMAL),
        None => (number, 10, MAX_DECIMAL),
    };
    let is_number = (1..=most).contains(&digits.len()) && digits.chars().all(|c| c.is_digit(radix));
    let point = is_number.then(|| u32::from_str_radix(digits, radix).ok())??;
    Some(char::from_u32(point).filter(|c| *c != '\0').unwrap_or(char::REPLACEMENT_CHARACTER))
}

/// `text` with its escapes and its references to characters replaced.
pub(crate) fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\\', '&']) {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if rest[at..].starts_with('\\') {
            let escaped = after.chars().next().filter(char::is_ascii_punctuation);
            out.push(escaped.unwrap_or('\\'));
            rest = &after[escaped.map_or(0, char::len_utf8)..];
        } else if let Some((character, length)) = reference(after) {
            out.push_str(&character);
            rest = &after[length..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `address` with what an address cannot have written as `%XX`.
pub(crate) fn address(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut out = String::with_capacity(address.len());
    for (at, byte) in bytes.iter().enumerate() {
        let is_escape = || bytes.get(at + 1..at + 3).is_some_and(|two| two.iter().all(u8::is_ascii_hexdigit));
        let is_kept =
            byte.is_ascii_alphanumeric() || b";/?:@&=+$,-_.!~*'()#".contains(byte) || (*byte == b'%' && is_escape());
        if is_kept {
            out.push(char::from(*byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Whether an address may run a program when it is followed.
pub(crate) fn is_unsafe(address: &str) -> bool {
    let plain: String = address.chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect();
    let plain = plain.to_ascii_lowercase();
    let is_picture = ["png", "gif", "jpeg", "webp"].iter().any(|kind| plain.starts_with(&format!("data:image/{kind}")));
    !is_picture && ["javascript:", "vbscript:", "file:", "data:"].iter().any(|scheme| plain.starts_with(scheme))
}
