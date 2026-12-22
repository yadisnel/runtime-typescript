//! The test vectors of RFC 4648, section 10, and those of the alphabet of Crockford.

use rt_std_encoding::{Alphabet, Base64, base32, base64, hex};

/// Plain text, base64, base32 and hexadecimal.
const VECTORS: [[&str; 4]; 7] = [
    ["", "", "", ""],
    ["f", "Zg==", "MY======", "66"],
    ["fo", "Zm8=", "MZXQ====", "666F"],
    ["foo", "Zm9v", "MZXW6===", "666F6F"],
    ["foob", "Zm9vYg==", "MZXW6YQ=", "666F6F62"],
    ["fooba", "Zm9vYmE=", "MZXW6YTB", "666F6F6261"],
    ["foobar", "Zm9vYmFy", "MZXW6YTBOI======", "666F6F626172"],
];

#[test]
fn base64_of_rfc_4648() {
    for [plain, text, ..] in VECTORS {
        let (plain, bare) = (plain.as_bytes(), text.trim_end_matches('='));
        for (url, strict) in [(false, false), (false, true), (true, false), (true, true)] {
            assert_eq!(base64::encode(plain, url, true), text.as_bytes());
            assert_eq!(base64::encode(plain, url, false), bare.as_bytes());
            assert_eq!(base64::decode(text.as_bytes(), Base64 { url, strict }).as_deref(), Ok(plain));
        }
        assert_eq!(base64::decode(bare.as_bytes(), Base64::default()).as_deref(), Ok(plain));
        assert_eq!(base64::decode(bare.as_bytes(), Base64 { url: true, strict: true }).as_deref(), Ok(plain));
    }
    assert_eq!(base64::encode(&[0xfb, 0xff], false, true), b"+/8=");
    assert_eq!(base64::encode(&[0xfb, 0xff], true, false), b"-_8");
}

#[test]
fn base32_of_rfc_4648() {
    for [plain, _, text, _] in VECTORS {
        let (plain, bare) = (plain.as_bytes(), text.trim_end_matches('='));
        assert_eq!(base32::encode(plain, Alphabet::Rfc4648, true), text.as_bytes());
        assert_eq!(base32::encode(plain, Alphabet::Rfc4648, false), bare.as_bytes());
        for text in [text, bare, &text.to_lowercase()] {
            assert_eq!(base32::decode(text.as_bytes(), Alphabet::Rfc4648).as_deref(), Ok(plain));
        }
    }
}

#[test]
fn base32_of_crockford() {
    let all: Vec<u8> = (0..32).collect();
    // Every value of five bits, from 0 to 31.
    let bytes = [0, 68, 50, 20, 199, 66, 84, 182, 53, 207, 132, 101, 58, 86, 215, 198, 117, 190, 119, 223];
    let text = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    assert_eq!(text.len(), all.len());
    assert_eq!(base32::encode(&bytes, Alphabet::Crockford, true), text);
    assert_eq!(base32::decode(text, Alphabet::Crockford).as_deref(), Ok(&bytes[..]));
    assert_eq!(base32::encode(b"f", Alphabet::Crockford, true), b"CR", "without padding");
    // `O` is 0; `I` and `L` are 1; hyphens are skipped in any place.
    for text in ["01110-111", "oiLl-OILi", "-0-1-1-1-0-1-1-1-"] {
        assert_eq!(
            base32::decode(text.as_bytes(), Alphabet::Crockford),
            base32::decode(b"01110111", Alphabet::Crockford),
            "{text}"
        );
    }
}

#[test]
fn hexadecimal_of_rfc_4648() {
    for [plain, .., text] in VECTORS {
        let (plain, lower) = (plain.as_bytes(), text.to_lowercase());
        assert_eq!(hex::encode(plain, true), text.as_bytes());
        assert_eq!(hex::encode(plain, false), lower.as_bytes());
        assert_eq!(hex::decode(text.as_bytes()).as_deref(), Ok(plain));
        assert_eq!(hex::decode(lower.as_bytes()).as_deref(), Ok(plain));
    }
}
