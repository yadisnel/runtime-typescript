//! The base64 of `atob` (021 FR-006).

use rt_std_web::forgiving::decode;

#[test]
fn blanks_and_padding_may_be_missing_or_there() {
    let cases: [(&str, Option<&[u8]>); 22] = [
        ("", Some(b"")),
        (" \t\n\x0c\r", Some(b"")),
        ("YWJj", Some(b"abc")),
        (" Y\nW J\tj ", Some(b"abc")),
        ("YWI=", Some(b"ab")),
        ("YWI", Some(b"ab")),
        ("YQ==", Some(b"a")),
        ("YQ", Some(b"a")),
        ("Y Q = =", Some(b"a")),
        // The bits that are left over do not count.
        ("YR", Some(b"a")),
        ("+/+/", Some(&[0xFB, 0xFF, 0xBF])),
        ("Y", None),
        ("YWJjY", None),
        ("YQ=", None),
        ("YWJj=", None),
        ("YWI==", None),
        ("Y===", None),
        ("====", None),
        ("=", None),
        ("-_-_", None),
        ("YW\u{b}Jj", None),
        ("ñ", None),
    ];
    for (text, expected) in cases {
        assert_eq!(decode(text.as_bytes()).as_deref(), expected, "{text:?}");
    }
}
