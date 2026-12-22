//! Generated data and texts, whole and damaged, against `rt-encoding-core`, which works one character at a time.

use rt_std_encoding::{Alphabet, Base64, base32, base64, hex};

/// A small generator, the same on every run.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        let limit = u64::try_from(limit).expect("a small number");
        usize::try_from(self.next() % limit).expect("a small number")
    }

    fn bytes(&mut self) -> Vec<u8> {
        let len = self.below(300);
        (0..len).map(|_| self.next().to_le_bytes()[3]).collect()
    }
}

const TEXTS: usize = 20_000;

#[test]
fn data_is_written_as_the_portable_crate_does_and_comes_back() {
    let mut noise = Noise(0x2545_f491_4f6c_dd1d);
    for _ in 0..TEXTS {
        let data = noise.bytes();
        let standard = base64::encode(&data, false, true);
        assert_eq!(standard, rt_encoding_core::base64(&data).as_bytes());
        assert_eq!(base64::encode(&data, true, false), rt_encoding_core::base64url(&data).as_bytes());
        assert_eq!(base64::decode(&standard, Base64 { url: false, strict: true }).as_ref(), Ok(&data));
        let text = base32::encode(&data, Alphabet::Rfc4648, false);
        assert_eq!(text, rt_encoding_core::base32(&data).as_bytes());
        assert_eq!(base32::decode(&text, Alphabet::Rfc4648).as_ref(), Ok(&data));
        let text = base32::encode(&data, Alphabet::Crockford, false);
        assert_eq!(base32::decode(&text, Alphabet::Crockford).as_ref(), Ok(&data));
        let text = hex::encode(&data, false);
        assert_eq!(text, rt_encoding_core::hex(&data).as_bytes());
        assert_eq!(hex::decode(&text).as_ref(), Ok(&data));
    }
}

/// Changes, removes or adds one character of `text`.
fn damage(text: &mut Vec<u8>, noise: &mut Noise) {
    const CHARS: &[u8] = b"AZaz0189+/-_=2B";
    let (at, c) = (noise.below(text.len() + 1), CHARS[noise.below(CHARS.len())]);
    match noise.below(3) {
        0 => text.insert(at, c),
        1 if at < text.len() => text[at] = c,
        _ => text.truncate(at),
    }
}

#[test]
fn a_damaged_text_gives_what_the_portable_crate_gives() {
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    let mut refused = 0;
    for _ in 0..TEXTS {
        let data = noise.bytes();
        let [mut standard, mut url, mut base32] = [
            base64::encode(&data, false, true),
            base64::encode(&data, true, false),
            base32::encode(&data, Alphabet::Rfc4648, true),
        ];
        for text in [&mut standard, &mut url, &mut base32] {
            damage(text, &mut noise);
        }
        let text = str::from_utf8(&url).expect("ASCII");
        let expected = rt_encoding_core::from_base64url(text);
        refused += usize::from(expected.is_none());
        assert_eq!(base64::decode(&url, Base64 { url: true, strict: false }).ok(), expected, "{text}");
        let text = str::from_utf8(&base32).expect("ASCII");
        assert_eq!(base32::decode(&base32, Alphabet::Rfc4648).ok(), rt_encoding_core::from_base32(text), "{text}");
        // The portable crate always asks for the padding of the standard alphabet.
        let text = str::from_utf8(&standard).expect("ASCII");
        if let Some(expected) = rt_encoding_core::from_base64(text) {
            assert_eq!(base64::decode(&standard, Base64::default()), Ok(expected), "{text}");
        } else if text.len() % 4 == 0 {
            assert!(base64::decode(&standard, Base64::default()).is_err(), "{text}");
        }
    }
    assert!(refused > TEXTS / 10 && refused < TEXTS * 9 / 10, "{refused}");
}
