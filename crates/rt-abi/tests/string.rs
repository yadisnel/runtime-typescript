//! The string representation of 004 (FR-011 to FR-014, SC-004): WTF-8 bytes with the byte length, the UTF-16 length,
//! the flags and a lazy hash; UTF-16 indexes through a lazy index; UTF-16 code-unit order; lone surrogates kept in
//! WTF-8 and replaced by U+FFFD on the way out; and `ERR_STRING_TOO_LONG` past 2^32 − 1 bytes.

use std::cmp::Ordering;
use std::str::FromStr;

use rt_abi::string::{
    ERR_ENCODING_INVALID_DATA, ERR_STRING_TOO_LONG, FLAG_ASCII, FLAG_INDEX_BUILT, FLAG_INTERNED, FLAG_LONE_SURROGATES,
    INDEX_STRIDE, JsString, MAX_BYTE_LENGTH, StringError, check_byte_length,
};

fn s(text: &str) -> JsString {
    JsString::from_str(text).expect("a short string")
}

fn units(text: &[u16]) -> JsString {
    JsString::from_utf16(text).expect("a short string")
}

const LEAD: u16 = 0xD83D;
const TRAIL: u16 = 0xDE00;

#[test]
fn the_lengths_count_bytes_and_utf16_units() {
    let cases: [(&str, u32, u32); 5] = [("", 0, 0), ("abc", 3, 3), ("ñ", 2, 1), ("€", 3, 1), ("😀", 4, 2)];
    for (text, bytes, length) in cases {
        let v = s(text);
        assert_eq!((v.byte_len(), v.len()), (bytes, length), "{text:?}");
        assert_eq!(v.is_empty(), length == 0);
        assert_eq!(v.as_wtf8(), text.as_bytes());
    }
}

#[test]
fn the_flags_tell_ascii_and_lone_surrogates() {
    assert_eq!(s("plain").flags(), FLAG_ASCII);
    assert_eq!(s("").flags(), FLAG_ASCII);
    assert_eq!(s("año").flags(), 0);
    let lone = units(&[u16::from(b'a'), LEAD]);
    assert_eq!(lone.flags(), FLAG_LONE_SURROGATES);
    assert!(lone.has_lone_surrogates() && !lone.is_ascii());
    let v = s("x");
    v.mark_interned();
    assert_eq!(v.flags(), FLAG_ASCII | FLAG_INTERNED);
}

#[test]
fn a_lone_surrogate_is_stored_as_its_three_byte_wtf8_encoding() {
    assert_eq!(units(&[LEAD]).as_wtf8(), [0xED, 0xA0, 0xBD]);
    assert_eq!(units(&[TRAIL]).as_wtf8(), [0xED, 0xB8, 0x80]);
    // A pair is one 4-byte code point, and a trail before a lead is two lone surrogates.
    assert_eq!(units(&[LEAD, TRAIL]).as_wtf8(), "😀".as_bytes());
    let reversed = units(&[TRAIL, LEAD]);
    assert_eq!((reversed.byte_len(), reversed.len()), (6, 2));
    assert!(reversed.has_lone_surrogates());
}

#[test]
fn concatenation_joins_a_lead_and_a_trail_into_one_code_point() {
    let joined = units(&[u16::from(b'a'), LEAD]).concat(&units(&[TRAIL, u16::from(b'b')])).expect("short");
    assert_eq!(joined.as_wtf8(), "a😀b".as_bytes());
    assert_eq!(joined.len(), 4);
    assert!(!joined.has_lone_surrogates());
    assert_eq!(joined, s("a😀b"));
    // Not joined when the trail is not right after the lead.
    let apart = units(&[LEAD]).concat(&s("x")).expect("short").concat(&units(&[TRAIL])).expect("short");
    assert!(apart.has_lone_surrogates());
    assert_eq!(apart.len(), 3);
    assert_eq!(s("ab").concat(&s("ç")).expect("short").flags(), 0);
    assert_eq!(s("ab").concat(&s("cd")).expect("short").flags(), FLAG_ASCII);
}

#[test]
fn every_code_unit_is_read_at_its_utf16_index() {
    let text: Vec<u16> = "a€😀b".encode_utf16().chain([LEAD, u16::from(b'z')]).collect();
    let v = units(&text);
    let read: Vec<u16> = (0..v.len()).map(|i| v.code_unit_at(i).expect("in range")).collect();
    assert_eq!(read, text);
    assert_eq!(v.code_unit_at(v.len()), None);
    assert_eq!(v.utf16_units().collect::<Vec<_>>(), text);
    // The byte offset is that of the code point holding the unit: both halves of a pair share it, and the length is
    // the end of the bytes.
    let offsets: Vec<Option<u32>> = (0..=v.len()).map(|i| v.byte_offset(i)).collect();
    assert_eq!(offsets, [Some(0), Some(1), Some(4), Some(4), Some(8), Some(9), Some(12), Some(13)]);
    assert_eq!(v.byte_offset(v.len() + 1), None);
}

#[test]
fn an_ascii_string_never_builds_an_index() {
    let v = s(&"x".repeat(1000));
    assert_eq!(v.code_unit_at(999), Some(u16::from(b'x')));
    assert_eq!(v.byte_offset(500), Some(500));
    assert_eq!(v.flags() & FLAG_INDEX_BUILT, 0);
    assert_eq!(v.index_entries(), 0);
}

#[test]
fn a_long_non_ascii_string_builds_its_index_once_and_reads_through_it() {
    // Pairs at every third position put some 64-unit marks in the middle of a pair.
    let mut text: Vec<u16> = Vec::new();
    for i in 0..1000_u16 {
        match i % 3 {
            0 => text.push(u16::from(b'a') + i % 26),
            1 => text.extend_from_slice(&[LEAD, TRAIL + i % 64]),
            _ => text.push(0x00E9),
        }
    }
    let v = units(&text);
    assert_eq!(v.flags() & FLAG_INDEX_BUILT, 0, "built only on first use");
    assert_eq!(v.code_unit_at(700), Some(text[700]));
    assert_ne!(v.flags() & FLAG_INDEX_BUILT, 0);
    assert_eq!(v.index_entries(), text.len().div_ceil(INDEX_STRIDE as usize));
    for (i, unit) in text.iter().enumerate() {
        let i = u32::try_from(i).expect("small");
        assert_eq!(v.code_unit_at(i), Some(*unit), "unit {i}");
    }
    let end = u32::try_from(text.len()).expect("small");
    assert_eq!(v.byte_offset(end), Some(v.byte_len()));
}

#[test]
fn comparison_follows_utf16_code_unit_order() {
    let pairs: [(&str, &str, Ordering); 7] = [
        ("a", "b", Ordering::Less),
        ("ab", "a", Ordering::Greater),
        ("", "", Ordering::Equal),
        // U+FF61 is before U+1F600 in code points and after it in UTF-16 order (0xFF61 > 0xD83D).
        ("\u{FF61}", "😀", Ordering::Greater),
        ("x\u{E000}", "x😀", Ordering::Greater),
        ("é", "😀", Ordering::Less),
        ("same€", "same€", Ordering::Equal),
    ];
    for (a, b, order) in pairs {
        assert_eq!(a.encode_utf16().cmp(b.encode_utf16()), order, "the reference order of {a:?} and {b:?}");
        assert_eq!(s(a).compare(&s(b)), order, "{a:?} against {b:?}");
        assert_eq!(s(b).compare(&s(a)), order.reverse(), "{b:?} against {a:?}");
    }
    // A lone lead (0xD800..0xDBFF) is before U+E000, and before a pair that starts with the same lead.
    assert_eq!(units(&[LEAD]).compare(&s("\u{E000}")), Ordering::Less);
    assert_eq!(units(&[LEAD]).compare(&units(&[LEAD, TRAIL])), Ordering::Less);
    assert_eq!(units(&[LEAD, 0xDC00]).compare(&units(&[LEAD, TRAIL])), Ordering::Less);
    assert_eq!(units(&[TRAIL]).compare(&units(&[LEAD, TRAIL])), Ordering::Greater);
}

#[test]
fn equality_and_hash_compare_bytes() {
    let a = s("héllo");
    let b = units(&"héllo".encode_utf16().collect::<Vec<_>>());
    assert_eq!(a, b);
    assert_eq!(a.cached_hash(), 0, "computed lazily");
    assert_eq!(a.hash(), b.hash());
    assert_ne!(a.cached_hash(), 0);
    assert_eq!(a.cached_hash(), a.hash());
    assert_ne!(s("héllo").hash(), s("hello").hash());
    assert_ne!(s("").hash(), 0, "0 means not yet computed");
    assert_ne!(a, s("hello"));
}

#[test]
fn a_lone_surrogate_leaves_the_process_as_u_fffd() {
    let v = units(&[u16::from(b'a'), LEAD, u16::from(b'b'), TRAIL]);
    assert_eq!(v.to_utf8().as_bytes(), b"a\xEF\xBF\xBDb\xEF\xBF\xBD");
    assert_eq!(s("plain €").to_utf8(), "plain €");
    assert!(matches!(s("plain €").to_utf8(), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn utf8_input_is_validated() {
    assert_eq!(JsString::from_utf8("€".as_bytes()).expect("valid"), s("€"));
    let wrong = JsString::from_utf8(b"ab\xFFcd").expect_err("invalid");
    assert_eq!(wrong, StringError::InvalidUtf8 { valid_up_to: 2 });
    assert_eq!(wrong.code(), ERR_ENCODING_INVALID_DATA);
    assert!(wrong.to_string().starts_with("ERR_ENCODING_INVALID_DATA: "));
    // The WTF-8 bytes of a surrogate are not UTF-8.
    assert!(JsString::from_utf8(&[0xED, 0xA0, 0xBD]).is_err());
    assert_eq!(JsString::from_utf8_lossy(b"a\xFFb").expect("short"), s("a\u{FFFD}b"));
}

#[test]
fn a_string_over_2_32_minus_1_bytes_is_err_string_too_long() {
    assert_eq!(MAX_BYTE_LENGTH, u64::from(u32::MAX));
    assert_eq!(check_byte_length(MAX_BYTE_LENGTH), Ok(u32::MAX));
    let too_long = check_byte_length(MAX_BYTE_LENGTH + 1).expect_err("too long");
    assert_eq!(too_long, StringError::TooLong { bytes: MAX_BYTE_LENGTH + 1 });
    assert_eq!(too_long.code(), ERR_STRING_TOO_LONG);
    assert!(too_long.to_string().starts_with("ERR_STRING_TOO_LONG: "));
    // Checked before any byte is copied: no 4 GiB allocation here.
    assert_eq!(s("ab").repeat(1 << 31).expect_err("too long").code(), ERR_STRING_TOO_LONG);
    assert_eq!(s("ab").repeat(u64::MAX).expect_err("too long").code(), ERR_STRING_TOO_LONG);
    assert_eq!(s("ab").repeat(3).expect("short"), s("ababab"));
    assert_eq!(s("ab").repeat(0).expect("short"), s(""));
}

#[test]
fn repeating_joins_a_trailing_lead_with_a_leading_trail() {
    let repeated = units(&[TRAIL, LEAD]).repeat(3).expect("short");
    assert_eq!(repeated, units(&[TRAIL, LEAD, TRAIL, LEAD, TRAIL, LEAD]));
    assert_eq!((repeated.len(), repeated.byte_len()), (6, 3 + 4 + 4 + 3));
    assert!(repeated.has_lone_surrogates());
    assert_eq!(units(&[LEAD]).repeat(2).expect("short").byte_len(), 6);
}
