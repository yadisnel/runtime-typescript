//! Base64, base32 and hexadecimal for `rt:encoding` (027 T003), with the vectors of RFC 4648, section 10.

use rt_abi::encoding_entry::{rt_bytes_from_encoded, rt_bytes_to_encoded};
use rt_abi::entry::rt_string_from_utf8;

use crate::bytes::{HEAP, bytes, empty, read, string, text};
use crate::common::Core;

const BASE64: i32 = 0;
const BASE32: i32 = 1;
const HEX: i32 = 2;
const OTHER_ALPHABET: i32 = 4;
const WHOLE: i32 = 8;

fn encoded(format: i32, data: &[u8]) -> String {
    let made = bytes(data, HEAP);
    // SAFETY: a live array of bytes and places inside it.
    text(unsafe { rt_bytes_to_encoded(format, made, 0, i64::try_from(data.len()).expect("a length"), HEAP) })
}

/// What the entry point gives and the bytes it leaves.
fn decoded(format: i32, source: &str) -> (i64, Vec<u8>) {
    let made = empty(i64::try_from(source.len()).expect("a length"), HEAP);
    // SAFETY: a live array of bytes without any and a live string.
    let length = unsafe { rt_bytes_from_encoded(format, made, string(source)) };
    (length, read(made))
}

#[test]
fn the_vectors_of_the_standard() {
    let _core = Core::start();
    for (data, base64, base32, hex) in [
        ("", "", "", ""),
        ("f", "Zg==", "MY======", "66"),
        ("fo", "Zm8=", "MZXQ====", "666F"),
        ("foo", "Zm9v", "MZXW6===", "666F6F"),
        ("foob", "Zm9vYg==", "MZXW6YQ=", "666F6F62"),
        ("fooba", "Zm9vYmE=", "MZXW6YTB", "666F6F6261"),
        ("foobar", "Zm9vYmFy", "MZXW6YTBOI======", "666F6F626172"),
    ] {
        for (format, expected) in [(BASE64 | WHOLE, base64), (BASE32 | WHOLE, base32), (HEX | OTHER_ALPHABET, hex)] {
            assert_eq!(encoded(format, data.as_bytes()), expected, "{format} {data}");
        }
        let length = i64::try_from(data.len()).expect("a length");
        for (format, source) in [(BASE64, base64), (BASE64 | WHOLE, base64), (BASE32, base32), (HEX, hex)] {
            assert_eq!(decoded(format, source), (length, data.as_bytes().to_vec()), "{format} {source}");
        }
    }
}

#[test]
fn the_other_alphabets_and_a_part_of_the_bytes() {
    let _core = Core::start();
    assert_eq!(encoded(BASE64 | OTHER_ALPHABET, &[0xfb, 0xff]), "-_8");
    assert_eq!(encoded(BASE32 | OTHER_ALPHABET, b"foobar"), "CSQPYRK1E8");
    assert_eq!(encoded(HEX, &[0xab, 1]), "ab01");
    assert_eq!(decoded(BASE64 | OTHER_ALPHABET, "-_8"), (2, vec![0xfb, 0xff]));
    assert_eq!(decoded(BASE32 | OTHER_ALPHABET, "csqp-yrkl-e8"), (6, b"foobar".to_vec()));
    let made = bytes(&[0, 0xab, 1, 9], HEAP);
    // SAFETY: a live array of bytes and places inside it.
    assert_eq!(text(unsafe { rt_bytes_to_encoded(HEX, made, 1, 3, HEAP) }), "ab01");
}

#[test]
fn the_place_of_what_does_not_belong() {
    let _core = Core::start();
    assert_eq!(decoded(BASE64, "Zm9*"), (!3, vec![]));
    assert_eq!(decoded(BASE32, "MZ1W"), (!2, vec![]));
    assert_eq!(decoded(HEX, "0g"), (!1, vec![]));
    assert_eq!(decoded(BASE64, "Zm 9v"), (3, b"foo".to_vec()));
    assert_eq!(decoded(BASE64 | WHOLE, "Zm 9v"), (!2, vec![]));
}
