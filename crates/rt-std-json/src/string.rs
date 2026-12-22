//! Strings between their JSON form and WTF-8.

use crate::arch::plain;
use crate::error::{Problem, SyntaxError};

/// The first low surrogate. The high ones come before it.
const LOW: u32 = 0xdc00;
/// The bytes of a surrogate in WTF-8.
const SURROGATE_LEN: usize = 3;

/// The place of the first backslash.
pub fn first_escape(content: &[u8]) -> Option<usize> {
    let mut at = plain(content);
    while *content.get(at)? != b'\\' {
        at += 1 + plain(&content[at + 1..]);
    }
    Some(at)
}

/// Gives to `push` the pieces of a string whose first escape is at `first`. The string starts at `base` in the text.
pub fn unescape(content: &[u8], first: usize, base: usize, mut push: impl FnMut(&[u8])) -> Result<(), SyntaxError> {
    push(&content[..first]);
    let mut at = first;
    while at < content.len() {
        if content[at] != b'\\' {
            // The byte that ended the last piece is the start of a character, not of an escape.
            let len = 1 + plain(&content[at + 1..]);
            push(&content[at..at + len]);
            at += len;
            continue;
        }
        let bad = SyntaxError::new(Problem::Escape, base + at);
        let (len, piece) = escape(&content[at + 1..]).ok_or(bad)?;
        push(piece.bytes());
        at += 1 + len;
    }
    Ok(())
}

/// What follows a backslash: its length and the character it stands for.
fn escape(rest: &[u8]) -> Option<(usize, Encoded)> {
    let code = match rest.first()? {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'b' => 0x08,
        b'f' => 0x0c,
        &same @ (b'"' | b'\\' | b'/') => same,
        b'u' => {
            let digits = rest[1..].first_chunk::<4>()?;
            let unit = digits.iter().try_fold(0, |unit, &b| Some(unit << 4 | char::from(b).to_digit(16)?))?;
            return Some((5, Encoded::new(unit)));
        }
        _ => return None,
    };
    Some((1, Encoded::new(code.into())))
}

/// The generalized UTF-8 of a code point, which may be a surrogate.
struct Encoded {
    bytes: [u8; 4],
    len: usize,
}

impl Encoded {
    fn new(code: u32) -> Self {
        let byte = |shift: u32, mark: u8, bits: u32| mark | (code >> shift & bits).to_le_bytes()[0];
        let tail = |shift| byte(shift, 0x80, 0x3f);
        let (bytes, len) = match code {
            0..0x80 => ([byte(0, 0, 0x7f), 0, 0, 0], 1),
            0x80..0x800 => ([byte(6, 0xc0, 0x1f), tail(0), 0, 0], 2),
            0x800..0x1_0000 => ([byte(12, 0xe0, 0x0f), tail(6), tail(0), 0], SURROGATE_LEN),
            _ => ([byte(18, 0xf0, 0x07), tail(12), tail(6), tail(0)], 4),
        };
        Self { bytes, len }
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// The surrogate at the start of `bytes`.
fn surrogate(bytes: &[u8]) -> Option<u32> {
    match *bytes {
        [0xed, second @ 0xa0..=0xbf, third, ..] => {
            Some(0xd000 | u32::from(second & 0x3f) << 6 | u32::from(third & 0x3f))
        }
        _ => None,
    }
}

/// Adds WTF-8 to a string: a high surrogate at its end and a low one at the start of `bytes` are one character.
pub fn push_wtf8(out: &mut Vec<u8>, bytes: &[u8]) {
    let last = out.len().checked_sub(SURROGATE_LEN);
    let high = last.and_then(|at| surrogate(&out[at..])).filter(|&unit| unit < LOW);
    let low = surrogate(bytes).filter(|&unit| unit >= LOW);
    if let (Some(at), Some(high), Some(low)) = (last, high, low) {
        out.truncate(at);
        out.extend_from_slice(Encoded::new(0x1_0000 + ((high - 0xd800) << 10) + (low - LOW)).bytes());
        out.extend_from_slice(&bytes[SURROGATE_LEN..]);
        return;
    }
    out.extend_from_slice(bytes);
}

/// Writes a string with its quotes as `JSON.stringify` does (ECMAScript, `QuoteJSONString`): a lone surrogate is escaped.
pub fn write_string(out: &mut Vec<u8>, string: &[u8]) {
    out.reserve(string.len() + 2);
    out.push(b'"');
    let mut rest = string;
    loop {
        let (clean, special) = rest.split_at(plain(rest));
        out.extend_from_slice(clean);
        let Some(&byte) = special.first() else { break };
        let mut len = 1;
        match byte {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x0c => out.extend_from_slice(b"\\f"),
            0..=0x1f => write_unit(out, byte.into()),
            _ => match surrogate(special) {
                Some(unit) => {
                    write_unit(out, unit);
                    len = SURROGATE_LEN;
                }
                None => out.push(byte),
            },
        }
        rest = &special[len..];
    }
    out.push(b'"');
}

/// Writes a code unit as `\u` and its four digits.
fn write_unit(out: &mut Vec<u8>, unit: u32) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    out.extend_from_slice(b"\\u");
    out.extend([12, 8, 4, 0].map(|shift| DIGITS[(unit >> shift & 0xf) as usize]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(content: &[u8]) -> Result<Vec<u8>, SyntaxError> {
        let first = first_escape(content).expect("an escape");
        let mut out = Vec::new();
        unescape(content, first, 10, |piece| push_wtf8(&mut out, piece)).map(|()| out)
    }

    #[test]
    fn every_escape_gives_its_character() {
        assert_eq!(read(br#"a\"\\\/\b\f\n\r\tz"#), Ok(b"a\"\\/\x08\x0c\n\r\tz".to_vec()));
        for (escaped, text) in [
            (r"\u0000", "\0"),
            (r"\u007F\u0080", "\u{7f}\u{80}"),
            (r"\u07ff\u0800", "\u{7ff}\u{800}"),
            (r"\uFFFF", "\u{ffff}"),
            (r"\ud83d\ude00 x", "\u{1f600} x"),
            (r"\udbff\udfff", "\u{10ffff}"),
            ("\\n\u{d55c}\u{d7ff}\\n", "\n\u{d55c}\u{d7ff}\n"),
        ] {
            assert_eq!(read(escaped.as_bytes()), Ok(text.as_bytes().to_vec()), "{escaped}");
        }
    }

    #[test]
    fn surrogates_join_only_with_their_pair() {
        const HIGH: &[u8] = b"\xed\xa0\xbd";
        const LOW: &[u8] = b"\xed\xb8\x80";
        let smile = "\u{1f600}".as_bytes();
        for (content, expected) in [
            (br"\ud83d".to_vec(), HIGH.to_vec()),
            (br"\ude00\ud83d".to_vec(), [LOW, HIGH].concat()),
            (br"\ud83d\ud83d\ude00".to_vec(), [HIGH, smile].concat()),
            // Half of the pair is written as it is in the text.
            ([HIGH, br"\ude00"].concat(), smile.to_vec()),
            ([&br"\ud83d"[..], LOW, b"."].concat(), [smile, b"."].concat()),
        ] {
            assert_eq!(read(&content), Ok(expected), "{content:x?}");
        }
    }

    #[test]
    fn other_escapes_are_errors_at_their_backslash() {
        for bad in [r"ab\x", r"ab\", r"ab\u12", r"ab\u12g4", r"ab\u+123", r"ab\U0041", r"ab\u"] {
            assert_eq!(read(bad.as_bytes()), Err(SyntaxError::new(Problem::Escape, 12)), "{bad}");
        }
    }

    #[test]
    fn strings_are_written_as_json_stringify_does() {
        let write = |bytes: &[u8]| {
            let mut out = Vec::new();
            write_string(&mut out, bytes);
            String::from_utf8(out).expect("UTF-8")
        };
        assert_eq!(write(b""), r#""""#);
        assert_eq!(write(b"a\"\\\n\r\t\x08\x0c/\x00\x1f\x7f"), "\"a\\\"\\\\\\n\\r\\t\\b\\f/\\u0000\\u001f\u{7f}\"");
        assert_eq!(write("\u{d55c}\u{d7ff}\u{1f600}\u{2028}".as_bytes()), "\"\u{d55c}\u{d7ff}\u{1f600}\u{2028}\"");
        assert_eq!(write(b"\xed\xa0\xbd-\xed\xbf\xbf"), r#""\ud83d-\udfff""#);
        // A string cut inside a character is written as it is.
        let mut out = Vec::new();
        write_string(&mut out, b"\xed");
        assert_eq!(out, b"\"\xed\"");
    }
}
