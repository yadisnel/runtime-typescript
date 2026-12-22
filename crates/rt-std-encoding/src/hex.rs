//! Hexadecimal (RFC 4648, section 8).

use crate::arch::Platform;
use crate::error::{Format, Malformed};
use crate::groups;

const LOWER: &[u8; 16] = b"0123456789abcdef";
const UPPER: &[u8; 16] = b"0123456789ABCDEF";
static VALUES: [u8; 256] = {
    let mut table = groups::values(LOWER);
    let mut c = b'A';
    while c <= b'F' {
        table[c as usize] = c - b'A' + 10;
        c += 1;
    }
    table
};

/// `data` in hexadecimal, as ASCII characters.
#[must_use]
pub fn encode(data: &[u8], upper: bool) -> Vec<u8> {
    encode_with(data, upper, Platform::detect())
}

fn encode_with(data: &[u8], upper: bool, platform: Platform) -> Vec<u8> {
    let digits = if upper { UPPER } else { LOWER };
    let mut out = vec![0; data.len() * 2];
    let done = platform.encode16(data, &mut out, digits);
    for (byte, text) in data[done..].iter().zip(out[done * 2..].as_chunks_mut().0) {
        *text = [digits[usize::from(byte >> 4)], digits[usize::from(byte & 0xf)]];
    }
    out
}

/// The bytes of a hexadecimal text in upper or lower case.
///
/// # Errors
///
/// A character that is not a digit, or an odd number of them.
pub fn decode(text: &[u8]) -> Result<Vec<u8>, Malformed> {
    decode_with(text, Platform::detect())
}

fn decode_with(text: &[u8], platform: Platform) -> Result<Vec<u8>, Malformed> {
    let mut out = vec![0; text.len() / 2];
    let malformed = |at| Malformed { format: Format::Hex, at };
    decode_to(text, &mut out, platform).map_err(malformed)?;
    if text.len() % 2 == 1 {
        digit(text, text.len() - 1).map_err(malformed)?;
        return Err(malformed(text.len()));
    }
    Ok(out)
}

/// Fills `out` with the bytes of the first digits of `text`, or gives the place of a character that is not one. The bytes
/// before it are written.
pub(crate) fn decode_to(text: &[u8], out: &mut [u8], platform: Platform) -> Result<(), usize> {
    let done = platform.decode16(text, out, &VALUES);
    for (i, byte) in out.iter_mut().enumerate().skip(done) {
        *byte = digit(text, 2 * i)? << 4 | digit(text, 2 * i + 1)?;
    }
    Ok(())
}

/// The value of the digit at `at`, or that place when there is none.
fn digit(text: &[u8], at: usize) -> Result<u8, usize> {
    let value = text.get(at).map_or(groups::BAD, |&c| VALUES[usize::from(c)]);
    if value == groups::BAD { Err(at) } else { Ok(value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch::tests::{changed, noise};

    #[test]
    fn every_platform_gives_the_same() {
        let portable = Platform::portable();
        for (len, upper) in (0..100).flat_map(|len| [(len, false), (len, true)]) {
            let data = noise(len);
            let text = encode_with(&data, upper, portable);
            for platform in Platform::all() {
                assert_eq!(encode_with(&data, upper, platform), text, "{platform:?} {len}");
                assert_eq!(decode_with(&text, platform).as_ref(), Ok(&data), "{platform:?} {len}");
            }
        }
    }

    #[test]
    fn every_character_in_every_place_of_a_block() {
        for (at, c) in changed(72) {
            let mut text = encode(&noise(36), false);
            text[at] = c;
            let expected = decode_with(&text, Platform::portable());
            assert_eq!(expected.is_ok(), c.is_ascii_hexdigit());
            for platform in Platform::all() {
                assert_eq!(decode_with(&text, platform), expected, "{platform:?}: {c:#x} at {at}");
            }
        }
    }
}
