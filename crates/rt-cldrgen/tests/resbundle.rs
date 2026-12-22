//! ICU's resource bundle text format, the subset of its data.

use rt_cldrgen::resbundle::{Res, parse};

#[test]
fn tables_strings_keys_and_comments() {
    let text = "\u{FEFF}// header\n/* block\n */ es{\n Version{\"2\"}\n \"%%ALIAS\"{\"x\"}\n \
                UCARules:process(uca_rules){\"../f\"}\n collations{ standard{ Sequence{ \"&a\" \"<b\\u00F1\\U0001F600\\\\\\\"\" } }\n empty{} } }\n";
    let (name, res) = parse(text).unwrap();
    assert_eq!(name, "es");
    assert_eq!(res.get("Version").and_then(Res::as_str), Some("2"));
    assert_eq!(res.get("%%ALIAS").and_then(Res::as_str), Some("x"));
    assert_eq!(res.get("UCARules").and_then(Res::as_str), Some("../f"));
    let seq = res.get("collations").and_then(|c| c.get("standard")).and_then(|s| s.get("Sequence"));
    assert_eq!(seq.and_then(Res::as_str), Some("&a<bñ😀\\\""));
    assert_eq!(res.get("collations").and_then(|c| c.get("empty")), Some(&Res::Table(vec![])));
    assert_eq!(res.get("missing"), None);
    assert_eq!(Res::Str("s".into()).get("k"), None);
    assert_eq!(res.as_str(), None);
}

#[test]
fn malformed_bundles_are_refused() {
    for bad in [
        "",
        "{}",
        "a",
        "a{",
        "a{\"x}",
        "a{\"x\"",
        "a{b}",
        "a{b{}",
        "a{} b",
        "a{\"\\q\"}",
        "a{\"\\u12\"}",
        "a{\"\\u1",
        "a{\"\\uD800\"}",
        "a{\"\"{}}",
        "a{:x{}}",
        "a{b:int{x}}",
        "a{b:int{1",
        "a{b:alias{}}",
        "a{{\"x\"}",
        "a{\"x\", b{}}",
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(parse("a{} /* unterminated").map(|(n, _)| n), Ok("a".into()));
    // A space may end a key.
    assert_eq!(parse("a {} ").map(|(n, _)| n), Ok("a".into()));
    // A table whose first key is quoted is a table, not a string.
    let (_, res) = parse("sh{ \"%%ALIAS\"{\"sr_Latn\"} b{\"c\"} }").unwrap();
    assert_eq!(res.get("%%ALIAS").and_then(Res::as_str), Some("sr_Latn"));
    assert_eq!(res.get("b").and_then(Res::as_str), Some("c"));
}

#[test]
fn arrays_numbers_and_aliases() {
    let text = "a{ d{ \"x\" \"y\", \"z\" } one{ \"x\", } n{ { \"1\", \"2\" } { b{\"c\"} }, :int{7} } \
                i:int{-5} v:intvector{ 1, 2,\n 3 } none:intvector{} l:alias{ \"/LOCALE/\" \"d\" } \
                b:bin{\"00\"} e{ \"\\$\\[＄\" } }";
    let (_, res) = parse(text).unwrap();
    let str = |s: &str| Res::Str(s.to_owned());
    let of = |key: &str| res.get(key).cloned().unwrap();
    assert_eq!(of("d"), Res::Array(vec![str("xy"), str("z")]));
    assert_eq!(of("one"), Res::Array(vec![str("x")]));
    let table = Res::Table(vec![("b".to_owned(), str("c"))]);
    let pair = Res::Array(vec![str("1"), str("2")]);
    assert_eq!(of("n"), Res::Array(vec![pair, table, Res::Ints(vec![7])]));
    assert_eq!(of("i"), Res::Ints(vec![-5]));
    assert_eq!(of("v"), Res::Ints(vec![1, 2, 3]));
    assert_eq!(of("none"), Res::Ints(vec![]));
    assert_eq!(of("l"), Res::Alias("/LOCALE/d".to_owned()));
    assert_eq!(of("b"), str("00"));
    assert_eq!(of("e"), str("$[＄"));
}
