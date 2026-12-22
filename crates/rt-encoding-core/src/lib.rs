//! Text encodings of bytes: base64 with padding (RFC 4648 §4), as XML signatures and certificates carry it; base64url
//! without padding (RFC 4648 §5), as JWT, PKCE and opaque tokens write it; base32 without padding (RFC 4648 §6), as the
//! secrets of TOTP are written; and lower-case hexadecimal, as digests are shown.
//!
//! ```
//! use rt_encoding_core::{base32, base64url, from_base32, from_base64url, hex};
//!
//! assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
//! assert_eq!(from_base64url("Zm9vYmE").as_deref(), Some(&b"fooba"[..]));
//! assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
//! assert_eq!(from_base32("mzxw6ytboi").as_deref(), Some(&b"foobar"[..]));
//! assert_eq!(hex(&[0x0f, 0xa0]), "0fa0");
//! ```
#![forbid(unsafe_code)]

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const HEX: &[u8; 16] = b"0123456789abcdef";

/// The low byte of `n`.
fn low(n: u32) -> u8 {
    n.to_le_bytes()[0]
}

/// `bytes` in base64 with padding.
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    let mut out = encode64(bytes, BASE64);
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

/// The bytes of base64 text with its padding, as RFC 4648 §4 writes it: a multiple of four characters, with `=` only
/// at the end; `None` for anything else, spaces and line breaks included. The bits left over in the last character are
/// not checked, as most decoders do.
#[must_use]
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(4) {
        return None;
    }
    // Taking at most two `=` from a multiple of four leaves 0, 2 or 3 characters in the last group, never the 1 that
    // could not hold a byte.
    let data = text.strip_suffix("==").or_else(|| text.strip_suffix('=')).unwrap_or(text);
    decode(data, 6, |c| BASE64.iter().position(|&a| a == c))
}

/// `bytes` in base64url without padding.
#[must_use]
pub fn base64url(bytes: &[u8]) -> String {
    encode64(bytes, BASE64URL)
}

/// `bytes` in the base64 alphabet `alphabet`, without padding.
fn encode64(bytes: &[u8], alphabet: &[u8; 64]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(alphabet[usize::from(low((n >> (18 - 6 * i)) & 63))]));
        }
    }
    out
}

/// The bytes of base64url text, with its whole padding or without any; `None` for anything else.
#[must_use]
pub fn from_base64url(text: &str) -> Option<Vec<u8>> {
    decode(unpadded(text, 4)?, 6, |c| BASE64URL.iter().position(|&a| a == c))
}

/// `bytes` in base32 without padding.
#[must_use]
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &b in bytes {
        acc = (acc << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(BASE32[usize::from(low((acc >> bits) & 31))]));
        }
        acc &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(char::from(BASE32[usize::from(low((acc << (5 - bits)) & 31))]));
    }
    out
}

/// The bytes of base32 text, in either case, with its whole padding or without any, and with or without surrounding
/// spaces; `None` for anything else.
#[must_use]
pub fn from_base32(text: &str) -> Option<Vec<u8>> {
    decode(unpadded(text.trim(), 8)?, 5, |c| BASE32.iter().position(|&a| a == c.to_ascii_uppercase()))
}

/// `text` without its padding, which fills the last group of `group` characters; `None` when it does not.
fn unpadded(text: &str, group: usize) -> Option<&str> {
    let data = text.trim_end_matches('=');
    let padding = text.len() - data.len();
    (padding == 0 || (padding < group && text.len().is_multiple_of(group))).then_some(data)
}

/// The bytes of `text` whose characters carry `width` bits each, as `value` maps them; `None` when the last character
/// has no bit of a byte.
fn decode(text: &str, width: u32, value: impl Fn(u8) -> Option<usize>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 6 / 8);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        acc = (acc << width) | u32::try_from(value(c)?).ok()?;
        bits += width;
        if bits >= 8 {
            bits -= 8;
            out.push(low(acc >> bits));
            acc &= (1 << bits) - 1;
        }
    }
    (bits < width).then_some(out)
}

/// `bytes` in lower-case hexadecimal.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
        s.push(char::from(HEX[usize::from(b >> 4)]));
        s.push(char::from(HEX[usize::from(b & 0xf)]));
        s
    })
}
