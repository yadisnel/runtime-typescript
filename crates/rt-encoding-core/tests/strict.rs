//! What a decoder refuses, against a decoder of the test that works bit by bit from the definition of RFC 4648.

use rt_encoding_core::{base32, base64, base64url, from_base32, from_base64, from_base64url};

const STANDARD: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// The bytes of `text`, or nothing when a character is foreign, a character carries no bit of a byte or the padding
/// does not fill the last group.
fn reference(text: &str, alphabet: &str, width: usize, group: usize, padding: Padding) -> Option<Vec<u8>> {
    let data = text.trim_end_matches('=');
    let filled = text.len().is_multiple_of(group) && text.len() - data.len() < group;
    let accepted = match padding {
        Padding::Required => filled,
        Padding::Optional => filled || data == text,
    };
    let mut bits = String::new();
    for c in data.chars() {
        let value = alphabet.find(c)?;
        bits.extend((0..width).rev().map(|bit| if value >> bit & 1 == 1 { '1' } else { '0' }));
    }
    if !accepted || bits.len() % 8 >= width {
        return None;
    }
    let whole = &bits[..bits.len() / 8 * 8];
    Some((0..whole.len()).step_by(8).map(|i| u8::from_str_radix(&whole[i..i + 8], 2).expect("eight bits")).collect())
}

#[derive(Clone, Copy)]
enum Padding {
    Required,
    Optional,
}

/// A repeatable sequence of numbers.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).expect("a small number")
    }
}

/// `text` with up to two characters changed, removed or added, always ASCII.
fn damaged(numbers: &mut Numbers, text: &str) -> String {
    const REPLACEMENTS: &[u8] = b"=AZaz0189+/-_ \n\0";
    let mut bytes = text.as_bytes().to_vec();
    for _ in 0..numbers.below(3) {
        let at = numbers.below(bytes.len() + 1);
        let new = REPLACEMENTS[numbers.below(REPLACEMENTS.len())];
        match numbers.below(3) {
            0 => bytes.insert(at, new),
            1 if at < bytes.len() => bytes[at] = new,
            _ if at < bytes.len() => drop(bytes.remove(at)),
            _ => bytes.push(new),
        }
    }
    String::from_utf8(bytes).expect("ASCII")
}

#[test]
fn a_last_character_without_a_whole_byte_is_refused() {
    for text in ["Z", "Zm9vY", "Zm9vYmFyZ"] {
        assert_eq!(from_base64url(text), None, "{text}");
    }
    for text in ["M", "MZX", "MZXW6Y", "MZXW6YTBM"] {
        assert_eq!(from_base32(text), None, "{text}");
    }
}

#[test]
fn padding_that_does_not_fill_the_last_group_is_refused() {
    for text in ["=", "====", "Zg=", "Zg===", "Zg======", "Zm9v=", "Zm9v===="] {
        assert_eq!(from_base64url(text), None, "{text}");
    }
    for text in ["=", "========", "MY=", "MY=====", "MZXW6YTB=", "MZXW6YTB========"] {
        assert_eq!(from_base32(text), None, "{text}");
    }
    assert_eq!(from_base64url("Zm8=").as_deref(), Some(&b"fo"[..]));
    assert_eq!(from_base32("MY======").as_deref(), Some(&b"f"[..]));
}

#[test]
fn generated_and_damaged_text_gives_what_the_definition_says() {
    let mut numbers = Numbers(0x1234_5678_9abc_def1);
    let mut refused = 0;
    for _ in 0..20_000 {
        let plain: Vec<u8> = (0..numbers.below(24)).map(|_| numbers.below(256).to_le_bytes()[0]).collect();
        assert_eq!(from_base64(&base64(&plain)).as_ref(), Some(&plain));
        assert_eq!(from_base64url(&base64url(&plain)).as_ref(), Some(&plain));
        assert_eq!(from_base32(&base32(&plain)).as_ref(), Some(&plain));

        let text = damaged(&mut numbers, &base64(&plain));
        assert_eq!(from_base64(&text), reference(&text, STANDARD, 6, 4, Padding::Required), "{text:?}");
        let text = damaged(&mut numbers, &base64url(&plain));
        assert_eq!(from_base64url(&text), reference(&text, URL, 6, 4, Padding::Optional), "{text:?}");
        let text = damaged(&mut numbers, &base32(&plain));
        let expected = reference(&text.trim().to_ascii_uppercase(), BASE32, 5, 8, Padding::Optional);
        refused += usize::from(expected.is_none());
        assert_eq!(from_base32(&text), expected, "{text:?}");
    }
    assert!(refused > 2_000, "{refused} texts refused");
}
