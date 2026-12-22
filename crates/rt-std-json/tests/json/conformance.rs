//! The cases of `JSONTestSuite` (026 SC-001): what JSON has to accept, what it has to refuse, and what each parser
//! decides, where rt does what `JSON.parse` does but for the depth (JD-022) and the bytes that are not UTF-8.

use crate::tree::{Tree, read, skip, write};
use rt_std_json::{Problem, Writer};

/// Every case of the suite: its name, with `t_` before those of its folder `test_transform`, and its bytes in
/// hexadecimal. `x*n+y` is `x` repeated `n` times and then `y`.
const SUITE: &str = include_str!("../data/jsontestsuite.tsv");

fn hex(digits: &str) -> Vec<u8> {
    let pairs = digits.as_bytes().chunks(2).map(|pair| std::str::from_utf8(pair).expect("ASCII"));
    pairs.map(|pair| u8::from_str_radix(pair, 16).expect("hexadecimal")).collect()
}

fn bytes(field: &str) -> Vec<u8> {
    let Some((unit, rest)) = field.split_once('*') else { return hex(field) };
    let (times, tail) = rest.split_once('+').unwrap_or((rest, ""));
    [hex(unit).repeat(times.parse().expect("a number")), hex(tail)].concat()
}

fn cases() -> impl Iterator<Item = (&'static str, Vec<u8>)> {
    let lines = SUITE.lines().filter(|line| !line.starts_with('#'));
    lines.map(|line| line.split_once('\t').expect("two fields")).map(|(name, field)| (name, bytes(field)))
}

#[test]
fn every_case_of_the_suite() {
    let mut count = [0; 4];
    for (name, text) in cases() {
        let tree = read(&text);
        assert_eq!(tree.as_ref().map(|_| ()).map_err(|e| *e), skip(&text), "{name}");
        match name.as_bytes()[0] {
            b'y' => assert!(tree.is_ok(), "{name}: {tree:?}"),
            b'n' => assert!(tree.is_err(), "{name}: {tree:?}"),
            b'i' => assert_eq!(tree.as_ref().err().map(|e| e.problem), left_open(name), "{name}"),
            _ => assert_eq!(tree.is_ok(), std::str::from_utf8(&text).is_ok(), "{name}: {tree:?}"),
        }
        let group = b"ynit".iter().position(|&g| g == name.as_bytes()[0]).expect("a group");
        count[group] += 1;
        if let Ok(tree) = tree {
            let mut w = Writer::new(Vec::new());
            write(&tree, &mut w);
            let again = read(&w.finish()).expect(name);
            // `JSON.stringify` writes an infinite number as `null` and the negative zero as `0`.
            let finite = |tree: &Tree| {
                format!("{tree:?}")
                    .replace("Number(inf)", "Null")
                    .replace("Number(-inf)", "Null")
                    .replace("Number(-0.0)", "Number(0.0)")
            };
            assert_eq!(finite(&again), finite(&tree), "{name}");
        }
    }
    assert_eq!(count, [95, 188, 35, 22]);
}

/// Why rt refuses a case that the standard leaves open, or `None` when it takes it.
fn left_open(name: &str) -> Option<Problem> {
    let refused = [
        ("i_structure_500_nested_arrays", None),
        ("i_structure_UTF-8_BOM_empty_object", Some(Problem::Unexpected)),
        ("i_string_utf16", Some(Problem::Utf8)),
        ("i_string_UTF-16", Some(Problem::Utf8)),
        ("i_string_UTF8_surrogate", Some(Problem::Utf8)),
        ("i_string_UTF-8_invalid", Some(Problem::Utf8)),
        ("i_string_invalid_utf-8", Some(Problem::Utf8)),
        ("i_string_iso_latin_1", Some(Problem::Utf8)),
        ("i_string_lone_utf8_continuation", Some(Problem::Utf8)),
        ("i_string_not_in_unicode_range", Some(Problem::Utf8)),
        ("i_string_overlong", Some(Problem::Utf8)),
        ("i_string_truncated-utf-8", Some(Problem::Utf8)),
    ];
    refused.iter().find(|(start, _)| name.starts_with(start)).and_then(|(_, problem)| *problem)
}

fn number(name: &str) -> f64 {
    let (_, text) = cases().find(|(n, _)| *n == name).expect(name);
    match read(&text) {
        Ok(Tree::Array(items)) => match items[..] {
            [Tree::Number(x)] => x,
            _ => panic!("{items:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn numbers_out_of_range_are_those_of_json_parse() {
    assert!(number("i_number_huge_exp").is_infinite());
    assert!(number("i_number_neg_int_huge_exp") < f64::MIN);
    assert_eq!(number("i_number_double_huge_neg_exp").to_bits(), 0);
    assert!((number("t_number_10000000000000000999") - 1e19).abs() < 1.0);
}
