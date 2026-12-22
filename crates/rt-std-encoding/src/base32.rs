//! Base32 (RFC 4648, section 6) and the base32 of Douglas Crockford.

use crate::arch::Platform;
use crate::error::{Format, Malformed};
use crate::groups::{self, PAD, Rules, SKIP, Shape};

const SHAPE: Shape = Shape { width: 5, bytes: 5, chars: 8 };
const RFC_4648: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

static RFC_4648_VALUES: [u8; 256] = {
    let mut table = both_cases(groups::values(RFC_4648));
    table[b'=' as usize] = PAD;
    table
};

static CROCKFORD_VALUES: [u8; 256] = {
    let mut table = groups::values(CROCKFORD);
    // The letters that a person takes for a digit.
    table[b'O' as usize] = 0;
    table[b'I' as usize] = 1;
    table[b'L' as usize] = 1;
    // Hyphens separate groups of characters.
    table[b'-' as usize] = SKIP;
    both_cases(table)
};

const fn both_cases(mut table: [u8; 256]) -> [u8; 256] {
    let mut c = b'A';
    while c <= b'Z' {
        table[c.to_ascii_lowercase() as usize] = table[c as usize];
        c += 1;
    }
    table
}

/// The characters of a base32 text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alphabet {
    /// `A` to `Z` and `2` to `7`.
    #[default]
    Rfc4648,
    /// The digits and the letters without `I`, `L`, `O` and `U`. It has no padding.
    Crockford,
}

/// `data` in base32, as ASCII characters. The alphabet of Crockford has no padding, whatever `pad` says.
#[must_use]
pub fn encode(data: &[u8], alphabet: Alphabet, pad: bool) -> Vec<u8> {
    encode_with(data, alphabet, pad, Platform::detect())
}

fn encode_with(data: &[u8], alphabet: Alphabet, pad: bool, platform: Platform) -> Vec<u8> {
    let (chars, pad) = match alphabet {
        Alphabet::Rfc4648 => (RFC_4648, pad),
        Alphabet::Crockford => (CROCKFORD, false),
    };
    groups::encode(data, SHAPE, chars, pad, |data, out| platform.encode32(data, out, chars))
}

/// The bytes of a base32 text in upper or lower case. In the alphabet of RFC 4648 it has its whole padding or none. In
/// that of Crockford hyphens are skipped, `O` is `0`, and `I` and `L` are `1`.
///
/// # Errors
///
/// A text that is not base32.
pub fn decode(text: &[u8], alphabet: Alphabet) -> Result<Vec<u8>, Malformed> {
    decode_with(text, alphabet, Platform::detect())
}

fn decode_with(text: &[u8], alphabet: Alphabet, platform: Platform) -> Result<Vec<u8>, Malformed> {
    let values = match alphabet {
        Alphabet::Rfc4648 => &RFC_4648_VALUES,
        Alphabet::Crockford => &CROCKFORD_VALUES,
    };
    let rules = Rules { values, skips: true, padded: false, canonical: false };
    groups::decode(text, SHAPE, rules, |text, out| platform.decode32(text, out, values))
        .map_err(|at| Malformed { format: Format::Base32, at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch::tests::{changed, noise};

    const ALPHABETS: [Alphabet; 2] = [Alphabet::Rfc4648, Alphabet::Crockford];

    #[test]
    fn every_platform_gives_the_same() {
        let portable = Platform::portable();
        for (len, alphabet) in (0..200).flat_map(|len| ALPHABETS.map(|alphabet| (len, alphabet))) {
            let data = noise(len);
            let text = encode_with(&data, alphabet, true, portable);
            for platform in Platform::all() {
                assert_eq!(encode_with(&data, alphabet, true, platform), text, "{platform:?} {len}");
                for text in [&text, &text.to_ascii_lowercase()] {
                    assert_eq!(decode_with(text, alphabet, platform).as_ref(), Ok(&data), "{platform:?} {len}");
                }
            }
        }
    }

    #[test]
    fn every_character_in_every_place_of_a_block() {
        for (alphabet, (at, c)) in ALPHABETS.into_iter().flat_map(|a| changed(40).map(move |change| (a, change))) {
            let mut text = encode(&noise(25), alphabet, true);
            text[at] = c;
            let expected = decode_with(&text, alphabet, Platform::portable());
            for platform in Platform::all() {
                assert_eq!(decode_with(&text, alphabet, platform), expected, "{platform:?}: {c:#x} at {at}");
            }
        }
    }
}
