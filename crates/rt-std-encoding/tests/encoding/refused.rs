//! What each decoder refuses, with the place of the error.

use rt_std_encoding::{Alphabet, Base64, Format, base32, base64, hex};

const LOOSE: Base64 = Base64 { url: false, strict: false };
const STRICT: Base64 = Base64 { url: false, strict: true };
const URL_STRICT: Base64 = Base64 { url: true, strict: true };

/// The place of the error, or nothing for a good text.
fn base64_at(text: &str, options: Base64) -> Option<usize> {
    base64::decode(text.as_bytes(), options).err().map(|e| e.at)
}

fn base32_at(text: &str, alphabet: Alphabet) -> Option<usize> {
    base32::decode(text.as_bytes(), alphabet).err().map(|e| e.at)
}

#[test]
fn base64_with_white_space() {
    for text in [" Zm9v", "Zm9v\r\n", "Z m\t9\x0cv", "Zg = =", "Zg==\n", " \n"] {
        assert_eq!(base64_at(text, LOOSE), None, "{text:?}");
        assert!(base64_at(text, STRICT).is_some(), "{text:?}");
    }
    assert_eq!(base64_at("Zm9v Zm9v", STRICT), Some(4));
    assert_eq!(base64_at("Zm9v\u{a0}Zm9v", LOOSE), Some(4), "only the white space of ASCII");
    // Lines of 76 characters, as MIME writes them.
    let data: Vec<u8> = (0..=255).cycle().take(1000).collect();
    let text = base64::encode(&data, false, true).chunks(76).collect::<Vec<_>>().join(&b"\r\n"[..]);
    assert_eq!(base64::decode(&text, LOOSE), Ok(data));
}

#[test]
fn base64_with_bad_padding() {
    let cases =
        [("Zg=", 3), ("Zg===", 4), ("Zm8==", 4), ("Zm9v=", 4), ("=", 0), ("====", 0), ("Zg=a", 3), ("Zg==Zg==", 4)];
    for (text, at) in cases {
        for options in [LOOSE, STRICT, URL_STRICT] {
            assert_eq!(base64_at(text, options), Some(at), "{text}");
        }
    }
    for (text, at) in [("Z", 1), ("Z===", 1), ("Zm9vZ", 5)] {
        assert_eq!(base64_at(text, LOOSE), Some(at), "a character without a whole byte: {text}");
    }
    for (text, at) in [("Zg", 2), ("Zm9vZm8", 7)] {
        assert_eq!((base64_at(text, STRICT), base64_at(text, LOOSE)), (Some(at), None), "{text}");
    }
}

#[test]
fn base64_with_bits_left_over() {
    for (text, at) in [("Zh==", 1), ("Zm9=", 2), ("Zm9vZh==", 5)] {
        assert_eq!((base64_at(text, STRICT), base64_at(text, LOOSE)), (Some(at), None), "{text}");
    }
    assert_eq!(base64_at("Zh", URL_STRICT), Some(1));
}

#[test]
fn base64_of_the_other_alphabet() {
    assert_eq!(base64_at("ab+/", URL_STRICT), Some(2));
    assert_eq!(base64_at("ab-_", LOOSE), Some(2));
}

#[test]
fn base32_that_is_malformed() {
    for text in ["MZXW1", "MZXW0", "MZXW8", "MZXW-", "MZXW "] {
        assert_eq!(base32_at(text, Alphabet::Rfc4648), Some(4), "{text}");
    }
    // One, three and six characters leave a character without a whole byte.
    for (text, at) in
        [("M", 1), ("MZX", 3), ("MZXW6Y", 6), ("MZX=====", 3), ("MY=====", 7), ("MY=======", 8), ("========", 0)]
    {
        assert_eq!(base32_at(text, Alphabet::Rfc4648), Some(at), "{text}");
    }
    for (text, at) in [("CU", 1), ("CR======", 2), ("C R", 1), ("C--", 3)] {
        assert_eq!(base32_at(text, Alphabet::Crockford), Some(at), "{text}");
    }
}

#[test]
fn hexadecimal_that_is_malformed() {
    let long = format!("{}g0", "0f".repeat(40));
    for (text, at) in [("0", 1), ("0g", 1), ("g", 0), ("0f0", 3), ("0f 0", 2), ("0x0f", 1), ("é", 0), (&long, 80)] {
        assert_eq!(hex::decode(text.as_bytes()).map_err(|e| e.at), Err(at), "{text}");
    }
}

#[test]
fn codes_and_messages() {
    let errors = [
        (base64::decode(b"*", LOOSE), Format::Base64, "ERR_BASE64", "invalid base64 at position 0"),
        (base32::decode(b"MY*", Alphabet::Rfc4648), Format::Base32, "ERR_BASE32", "invalid base32 at position 2"),
        (hex::decode(b"0"), Format::Hex, "ERR_HEX", "invalid hexadecimal at position 1"),
    ];
    for (result, format, code, message) in errors {
        let error = result.expect_err(code);
        assert_eq!((error.format, error.code(), error.to_string().as_str()), (format, code, message));
    }
}
