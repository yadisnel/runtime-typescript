//! The headers of a message: ASCII lines, with the other letters in the words of RFC 2047.

use rt_std_encoding::base64;

use crate::address::Address;

/// The length that a line has at most when its words allow it (RFC 5322, section 2.1.1).
const WIDTH: usize = 78;
/// The longest word that goes as it is: a line has at most 998 bytes.
const LONGEST_WORD: usize = 900;
/// The bytes of text in an encoded word: with its marks it has 64 characters, and
/// RFC 2047 allows 76 in the line.
const WORD_BYTES: usize = 39;

/// Whether `name` is one of a header.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_graphic() && byte != b':')
}

/// Adds a header whose value is `words`. A line breaks before a word that does not fit in it.
pub fn write<'a>(name: &str, words: impl IntoIterator<Item = &'a str>, out: &mut String) {
    let start = out.len();
    out.push_str(name);
    out.push(':');
    let mut line = start;
    for word in words {
        if out.len() - line + 1 + word.len() > WIDTH && out.len() > start + name.len() + 1 {
            out.push_str("\r\n");
            line = out.len();
        }
        out.push(' ');
        out.push_str(word);
    }
    out.push_str("\r\n");
}

/// The words of a free text, as they are or encoded. `None` when it has a control character: a line break starts another
/// header.
pub fn text(value: &str) -> Option<Vec<String>> {
    if value.contains(char::is_control) {
        return None;
    }
    // A text with `=?` can look like an encoded word, and one with two spaces together loses them in a line break.
    let is_plain = value.is_ascii()
        && !value.contains("=?")
        && !value.contains("  ")
        && value.trim() == value
        && value.split(' ').all(|word| word.len() <= LONGEST_WORD);
    if is_plain {
        Some(value.split(' ').filter(|word| !word.is_empty()).map(str::to_owned).collect())
    } else {
        Some(encoded(value))
    }
}

/// The encoded words of a text. No character is cut in two.
fn encoded(value: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = value;
    while !rest.is_empty() {
        let (word, after) = rest.split_at(rest.floor_char_boundary(WORD_BYTES));
        let word: String = base64::encode(word.as_bytes(), false, true).into_iter().map(char::from).collect();
        words.push(format!("=?UTF-8?B?{word}?="));
        rest = after;
    }
    words
}

/// The words of a list of addresses.
pub fn addresses(list: &[Address]) -> Option<Vec<String>> {
    let mut words = Vec::new();
    for (at, address) in list.iter().enumerate() {
        let end = if at + 1 < list.len() { "," } else { "" };
        let Some(name) = &address.name else {
            words.push(format!("{}{end}", address.email()));
            continue;
        };
        let is_atom = |byte: u8| byte.is_ascii_alphanumeric() || b" !#$%&'*+-/=?^_`{|}~".contains(&byte);
        if name.contains(char::is_control) {
            return None;
        }
        if name.bytes().all(is_atom) || !name.is_ascii() || name.len() > LONGEST_WORD {
            words.extend(text(name)?);
        } else {
            words.push(format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")));
        }
        words.push(format!("<{}>{end}", address.email()));
    }
    Some(words)
}

/// The words of `Content-Disposition` with the name of a file (RFC 6266 and RFC 2231).
pub fn disposition(kind: &str, file: &str) -> Vec<String> {
    let simple: String =
        file.chars().map(|c| if c.is_ascii_graphic() && !"\"\\%".contains(c) || c == ' ' { c } else { '_' }).collect();
    let mut words = vec![format!("{kind};")];
    if simple == file {
        words.push(format!("filename=\"{simple}\""));
        return words;
    }
    words.push(format!("filename=\"{simple}\";"));
    let exact = file.bytes().map(|byte| {
        let is_plain = byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
        if is_plain { char::from(byte).to_string() } else { format!("%{byte:02X}") }
    });
    words.push(format!("filename*=UTF-8''{}", exact.collect::<String>()));
    words
}
