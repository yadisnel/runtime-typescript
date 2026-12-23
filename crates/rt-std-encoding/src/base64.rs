//! Base64 (RFC 4648, sections 4 and 5).

use crate::arch::Platform;
use crate::error::{Format, Malformed};
use crate::groups::{self, PAD, Rules, SKIP, Shape};

const SHAPE: Shape = Shape { width: 6, bytes: 3, chars: 4 };
const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
static STANDARD_VALUES: [u8; 256] = values(STANDARD);
static URL_VALUES: [u8; 256] = values(URL);

const fn values(alphabet: &[u8; 64]) -> [u8; 256] {
    let mut table = groups::values(alphabet);
    table[b'=' as usize] = PAD;
    // The white space of ASCII, as the Infra standard lists it.
    table[b' ' as usize] = SKIP;
    table[b'\t' as usize] = SKIP;
    table[b'\n' as usize] = SKIP;
    table[b'\r' as usize] = SKIP;
    table[0x0c] = SKIP;
    table
}

/// The characters of an alphabet, and the value or the mark of each character.
pub(crate) const fn tables(url: bool) -> (&'static [u8; 64], &'static [u8; 256]) {
    if url { (URL, &URL_VALUES) } else { (STANDARD, &STANDARD_VALUES) }
}

/// What [`decode`] accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// The alphabet with `-` and `_` in place of `+` and `/`.
    pub url: bool,
    /// Refuses white space and bits left over that are not zero. The standard alphabet also needs its padding.
    pub strict: bool,
}

/// `data` in base64, as ASCII characters.
#[must_use]
pub fn encode(data: &[u8], url: bool, pad: bool) -> Vec<u8> {
    encode_with(data, url, pad, Platform::detect())
}

fn encode_with(data: &[u8], url: bool, pad: bool, platform: Platform) -> Vec<u8> {
    let alphabet = if url { URL } else { STANDARD };
    groups::encode(data, SHAPE, alphabet, pad, |data, out| platform.encode64(data, out, alphabet))
}

/// The bytes of a base64 text, with its whole padding or without any.
///
/// # Errors
///
/// A text that is not base64 or that `options` refuses.
pub fn decode(text: &[u8], options: Options) -> Result<Vec<u8>, Malformed> {
    decode_with(text, options, Platform::detect())
}

fn decode_with(text: &[u8], options: Options, platform: Platform) -> Result<Vec<u8>, Malformed> {
    let Options { url, strict } = options;
    let (alphabet, values) = tables(url);
    let rules = Rules { values, skips: !strict, padded: strict && !url, canonical: strict };
    groups::decode(text, SHAPE, rules, |text, out| platform.decode64(text, out, alphabet, values))
        .map_err(|at| Malformed { format: Format::Base64, at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch::tests::{changed, noise};

    #[test]
    fn every_platform_gives_the_same() {
        let portable = Platform::portable();
        for (len, url) in (0..200).flat_map(|len| [(len, false), (len, true)]) {
            let data = noise(len);
            let text = encode_with(&data, url, true, portable);
            for platform in Platform::all() {
                assert_eq!(encode_with(&data, url, true, platform), text, "{platform:?} {len}");
                for strict in [false, true] {
                    let options = Options { url, strict };
                    assert_eq!(decode_with(&text, options, platform).as_ref(), Ok(&data), "{platform:?} {len}");
                }
            }
        }
    }

    #[test]
    fn every_character_in_every_place_of_a_block() {
        let options = [false, true].map(|url| Options { url, strict: false });
        for (options, (at, c)) in options.into_iter().flat_map(|o| changed(100).map(move |change| (o, change))) {
            let mut text = encode(&noise(75), options.url, true);
            text[at] = c;
            let expected = decode_with(&text, options, Platform::portable());
            for platform in Platform::all() {
                assert_eq!(decode_with(&text, options, platform), expected, "{platform:?}: {c:#x} at {at}");
            }
        }
    }
}
