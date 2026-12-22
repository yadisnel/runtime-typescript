//! The test vectors of RFC 4648 §10, without padding, and what is not valid text.

use rt_encoding_core::{base32, base64, base64url, from_base32, from_base64, from_base64url, hex};

const VECTORS: [&str; 7] = ["", "f", "fo", "foo", "foob", "fooba", "foobar"];

#[test]
fn base64url_writes_the_vectors_of_rfc_4648_without_padding() {
    let expected = ["", "Zg", "Zm8", "Zm9v", "Zm9vYg", "Zm9vYmE", "Zm9vYmFy"];
    for (plain, text) in VECTORS.iter().zip(expected) {
        assert_eq!(base64url(plain.as_bytes()), text);
        assert_eq!(from_base64url(text).as_deref(), Some(plain.as_bytes()));
    }
    assert_eq!(from_base64url("Zg==").as_deref(), Some(&b"f"[..]), "padding is accepted");
    assert_eq!(base64url(&[0xfb, 0xff]), "-_8", "the url alphabet");
}

#[test]
fn base32_writes_the_vectors_of_rfc_4648_without_padding() {
    let expected = ["", "MY", "MZXQ", "MZXW6", "MZXW6YQ", "MZXW6YTB", "MZXW6YTBOI"];
    for (plain, text) in VECTORS.iter().zip(expected) {
        assert_eq!(base32(plain.as_bytes()), text);
        assert_eq!(from_base32(text).as_deref(), Some(plain.as_bytes()));
    }
    assert_eq!(from_base32(" mzxw6=== ").as_deref(), Some(&b"foo"[..]), "lower case, padding and spaces");
}

#[test]
fn what_is_not_in_the_alphabet_is_refused() {
    for bad in ["Zm9v+", "Zm9v/", "a b", "é"] {
        assert_eq!(from_base64url(bad), None, "{bad}");
    }
    for bad in ["MZXW1", "MZXW0", "MZ-X", "ñ"] {
        assert_eq!(from_base32(bad), None, "{bad}");
    }
}

#[test]
fn every_byte_goes_and_comes_back() {
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(from_base64url(&base64url(&all)), Some(all.clone()));
    assert_eq!(from_base32(&base32(&all)), Some(all.clone()));
    let text = hex(&all);
    assert_eq!(text.len(), 512);
    assert!(text.starts_with("000102") && text.ends_with("fdfeff"), "{text}");
    assert_eq!(hex(&[]), "");
}

#[test]
fn base64_writes_the_vectors_of_rfc_4648_with_padding() {
    let expected = ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"];
    for (plain, text) in VECTORS.iter().zip(expected) {
        assert_eq!(base64(plain.as_bytes()), text);
        assert_eq!(from_base64(text).as_deref(), Some(plain.as_bytes()));
    }
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=", "the standard alphabet");
    for bad in ["Zg", "Zg=", "Z===", "Zm9v\n", "Zm 9", "Zm9-", "=Zm9", "Zg=a"] {
        assert_eq!(from_base64(bad), None, "{bad:?}");
    }
}
