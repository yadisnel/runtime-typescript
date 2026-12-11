//! WTF-8, the encoding of JavaScript strings that may hold lone surrogates: the parts of `hstr::wtf8` (itself the
//! `wtf8` module of Rust's standard library) that the copy of SWC calls, written without `unsafe`. A WTF-8 string is
//! kept as bytes; a lone surrogate is its 3-byte sequence, and a pair is always the 4-byte code point.

use std::borrow::Cow;
use std::fmt;

/// The first surrogate, the first trail surrogate, the first code point after them and the last code point.
const LEADS: u32 = 0xD800;
const TRAILS: u32 = 0xDC00;
const AFTER_SURROGATES: u32 = 0xE000;
const LAST: u32 = 0x10_FFFF;

/// A Unicode code point, a lone surrogate included.
#[derive(Eq, PartialEq, Ord, PartialOrd, Clone, Copy, Hash)]
pub struct CodePoint {
    value: u32,
}

impl fmt::Debug for CodePoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "U+{:04X}", self.value)
    }
}

impl CodePoint {
    /// The code point `value`, or `None` above U+10FFFF.
    pub const fn from_u32(value: u32) -> Option<CodePoint> {
        if value <= LAST {
            Some(CodePoint { value })
        } else {
            None
        }
    }

    /// The code point of a `char`.
    pub const fn from_char(value: char) -> CodePoint {
        CodePoint {
            value: value as u32,
        }
    }

    /// The numeric value.
    pub fn to_u32(&self) -> u32 {
        self.value
    }

    /// The `char`, or `None` for a surrogate.
    pub fn to_char(&self) -> Option<char> {
        char::from_u32(self.value)
    }

    /// The `char`, or U+FFFD for a surrogate.
    pub fn to_char_lossy(&self) -> char {
        self.to_char().unwrap_or('\u{FFFD}')
    }

    /// Whether the code point is ASCII.
    pub fn is_ascii(&self) -> bool {
        self.value < 0x80
    }
}

/// A growable WTF-8 string.
#[derive(Eq, PartialEq, Ord, PartialOrd, Clone, Hash, Default)]
pub struct Wtf8Buf {
    bytes: Vec<u8>,
}

impl fmt::Debug for Wtf8Buf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        debug(&self.bytes, formatter)
    }
}

impl From<&str> for Wtf8Buf {
    fn from(s: &str) -> Wtf8Buf {
        Wtf8Buf {
            bytes: s.as_bytes().to_vec(),
        }
    }
}

impl Wtf8Buf {
    /// An empty string.
    pub fn new() -> Wtf8Buf {
        Wtf8Buf::default()
    }

    /// An empty string with room for `n` bytes.
    pub fn with_capacity(n: usize) -> Wtf8Buf {
        Wtf8Buf {
            bytes: Vec::with_capacity(n),
        }
    }

    /// Appends UTF-8 text.
    pub fn push_str(&mut self, other: &str) {
        self.bytes.extend_from_slice(other.as_bytes());
    }

    /// Appends a `char`.
    pub fn push_char(&mut self, c: char) {
        let mut buf = [0; 4];
        self.push_str(c.encode_utf8(&mut buf));
    }

    /// Appends a code point; a trail surrogate right after a lone lead joins it into one code point, as the same
    /// UTF-16 units would read.
    pub fn push(&mut self, code_point: CodePoint) {
        let trail = code_point.value;
        if (TRAILS..AFTER_SURROGATES).contains(&trail)
            && let Some(lead) = self.final_lead_surrogate()
        {
            let keep = self.bytes.len() - 3;
            self.bytes.resize(keep, 0);
            encode(
                &mut self.bytes,
                0x1_0000 + ((lead - LEADS) << 10) + (trail - TRAILS),
            );
            return;
        }
        encode(&mut self.bytes, code_point.value);
    }

    /// The lead surrogate the bytes end with, if any.
    fn final_lead_surrogate(&self) -> Option<u32> {
        match self.bytes.as_slice() {
            [.., 0xED, b2 @ 0xA0..=0xAF, b3] => {
                Some(0xD000 | (u32::from(*b2 & 0x3F) << 6) | u32::from(*b3 & 0x3F))
            }
            _ => None,
        }
    }

    /// The WTF-8 bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The text, when it holds no lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.bytes).ok()
    }

    /// The text with U+FFFD in place of each lone surrogate.
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        to_string_lossy(&self.bytes)
    }

    /// The length in bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the string is empty.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

/// Appends the WTF-8 bytes of a code point, a lone surrogate included.
fn encode(out: &mut Vec<u8>, code_point: u32) {
    let byte = |v: u32| v.to_le_bytes()[0];
    let tail = |shift: u32| byte(0x80 | ((code_point >> shift) & 0x3F));
    match code_point {
        0..0x80 => out.push(byte(code_point)),
        0x80..0x800 => out.extend([byte(0xC0 | (code_point >> 6)), tail(0)]),
        0x800..0x1_0000 => out.extend([byte(0xE0 | (code_point >> 12)), tail(6), tail(0)]),
        _ => out.extend([byte(0xF0 | (code_point >> 18)), tail(12), tail(6), tail(0)]),
    }
}

/// The text of WTF-8 bytes in pieces: UTF-8 runs and the lone surrogates between them.
fn pieces(bytes: &[u8]) -> impl Iterator<Item = Result<&str, u32>> {
    let mut rest = bytes;
    let mut pending: Option<u32> = None;
    std::iter::from_fn(move || {
        if let Some(surrogate) = pending.take() {
            return Some(Err(surrogate));
        }
        if rest.is_empty() {
            return None;
        }
        match std::str::from_utf8(rest) {
            Ok(text) => {
                rest = &[];
                Some(Ok(text))
            }
            Err(e) => {
                let (valid, tail) = rest.split_at(e.valid_up_to());
                // Bytes this crate wrote are WTF-8: what UTF-8 refuses is a 3-byte surrogate.
                let surrogate =
                    0xD000 | (u32::from(tail[1] & 0x3F) << 6) | u32::from(tail[2] & 0x3F);
                rest = &tail[3..];
                let text = std::str::from_utf8(valid).unwrap_or_default();
                if text.is_empty() {
                    Some(Err(surrogate))
                } else {
                    pending = Some(surrogate);
                    Some(Ok(text))
                }
            }
        }
    })
}

/// The text of WTF-8 bytes with U+FFFD in place of each lone surrogate.
pub fn to_string_lossy(bytes: &[u8]) -> Cow<'_, str> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(bytes.len());
    for piece in pieces(bytes) {
        match piece {
            Ok(text) => out.push_str(text),
            Err(_) => out.push('\u{FFFD}'),
        }
    }
    Cow::Owned(out)
}

/// The `Debug` text of `Wtf8` in the original: the text between quotes, unescaped, each lone surrogate as
/// `\u{XXXX}`.
pub fn debug(bytes: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("\"")?;
    for piece in pieces(bytes) {
        match piece {
            Ok(text) => f.write_str(text)?,
            Err(surrogate) => write!(f, "\\u{{{surrogate:X}}}")?,
        }
    }
    f.write_str("\"")
}

/// The code points of WTF-8 bytes this crate wrote, lone surrogates included.
pub fn code_points(bytes: &[u8]) -> impl Iterator<Item = CodePoint> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let lead = *bytes.get(at)?;
        let width = match lead {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            _ => 4,
        };
        let mut value = u32::from(lead) & (0xFF >> (width + usize::from(width > 1)));
        for &b in bytes.get(at + 1..at + width).unwrap_or_default() {
            value = (value << 6) | u32::from(b & 0x3F);
        }
        at += width;
        CodePoint::from_u32(value)
    })
}
