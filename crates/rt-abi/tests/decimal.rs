//! The arithmetic of `decimal` (022 FR-004). `data/decimal.tsv` has random operations with the results that the
//! integers of Python give, which `data/decimal.py` writes.

use rt_abi::decimal::Decimal;
use rt_abi::decimal_math::{
    DecimalError, Rounding, add, compare, divide, from_number, multiply, negated, parse, remainder, round, to_long,
    to_number, to_text, trimmed, with_scale,
};

type Result<T> = std::result::Result<T, DecimalError>;

fn value(text: &str) -> Decimal {
    let (coefficient, scale) = text.split_once('/').expect("a coefficient and a scale");
    let coefficient: i128 = coefficient.parse().expect("a coefficient");
    Decimal::new(coefficient < 0, coefficient.unsigned_abs(), scale.parse().expect("a scale")).expect("a decimal")
}

fn mode(text: &str) -> Rounding {
    Rounding::ALL[text.parse::<usize>().expect("a mode")]
}

fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("{text} is not a number"))
}

fn shown(result: Result<Decimal>) -> String {
    result.map_or_else(
        |failure| format!("{failure:?}"),
        |v| format!("{}{}/{}", if v.is_negative() { "-" } else { "" }, v.coefficient(), v.scale()),
    )
}

/// The result of a line of the corpus.
fn result(operation: &str, args: &[&str]) -> String {
    match (operation, args) {
        ("add", [a, b]) => shown(add(value(a), value(b))),
        ("multiply", [a, b]) => shown(multiply(value(a), value(b))),
        ("compare", [a, b]) => (compare(value(a), value(b)) as i32).to_string(),
        ("remainder", [a, b]) => shown(remainder(value(a), value(b))),
        ("divide", [a, b, rounding]) => shown(divide(value(a), value(b), None, mode(rounding))),
        ("divide_to", [a, b, scale, rounding]) => {
            shown(divide(value(a), value(b), Some(number(scale)), mode(rounding)))
        }
        ("round", [a, scale, rounding]) => shown(round(value(a), number(scale), mode(rounding))),
        ("with_scale", [a, scale]) => shown(with_scale(value(a), number(scale))),
        ("to_long", [a, rounding]) => {
            to_long(value(a), mode(rounding)).map_or_else(|failure| format!("{failure:?}"), |long| long.to_string())
        }
        ("to_number", [a]) => to_number(value(a)).to_bits().to_string(),
        ("from_number", [bits, scale, rounding]) => {
            shown(from_number(f64::from_bits(number(bits)), number(scale), mode(rounding)))
        }
        _ => panic!("the corpus has no operation {operation} of {} arguments", args.len()),
    }
}

#[test]
fn the_operations_of_the_corpus_give_its_results() {
    let mut wrong = Vec::new();
    for line in include_str!("data/decimal.tsv").lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [operation, args @ .., expected] = &fields[..] else { panic!("a line with no result: {line}") };
        let given = result(operation, args);
        if given != *expected {
            wrong.push(format!("{line}: {given}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn parsed(text: &str) -> String {
    parse(text.as_bytes()).map_or_else(|failure| format!("{failure:?}"), to_text)
}

#[test]
fn a_text_keeps_the_scale_it_is_written_with() {
    let cases = [
        ("0", "0"),
        ("-0", "0"),
        ("+1.50", "1.50"),
        (".5", "0.5"),
        ("5.", "5"),
        ("007.10", "7.10"),
        ("1e3", "1000"),
        ("1.5E+1", "15"),
        ("15e-1", "1.5"),
        ("-1.20e-2", "-0.0120"),
        ("120e-1", "12.0"),
        ("0e5", "0"),
        ("0.00", "0.00"),
        ("0e-40", "0.0000000000000000000000000000"),
        ("9999999999999999999999999999", "9999999999999999999999999999"),
        ("0.0000000000000000000000000001", "0.0000000000000000000000000001"),
        ("1.00000000000000000000000000000000000", "1.000000000000000000000000000"),
        ("10e-29", "0.0000000000000000000000000001"),
    ];
    for (text, expected) in cases {
        assert_eq!(parsed(text), expected, "{text}");
    }
}

#[test]
fn a_text_that_is_no_decimal_says_why() {
    for text in
        ["", "+", ".", "e5", "1e", "1e+", "1.2.3", " 1", "1 ", "0x10", "1_000", "NaN", "Infinity", "--1", "1e5.0"]
    {
        assert_eq!(parsed(text), "Syntax", "{text}");
    }
    for text in
        ["10000000000000000000000000000", "1e28", "1e-29", "1e99999999999999999999", "1.0000000000000000000000000001"]
    {
        assert_eq!(parsed(text), "Range", "{text}");
    }
}

#[test]
fn a_scale_is_one_of_0_to_28() {
    let one = parse(b"1").expect("a decimal");
    for scale in [-1, 29] {
        assert_eq!(round(one, scale, Rounding::HalfEven), Err(DecimalError::Range));
        assert_eq!(with_scale(one, scale), Err(DecimalError::Range));
        assert_eq!(divide(one, one, Some(scale), Rounding::HalfEven), Err(DecimalError::Range));
        assert_eq!(from_number(1.0, scale, Rounding::HalfEven), Err(DecimalError::Range));
    }
}

#[test]
fn zero_has_no_sign_and_the_zeros_at_the_end_can_go() {
    let zero = parse(b"0.00").expect("a decimal");
    assert_eq!(negated(zero), zero);
    assert_eq!(to_text(trimmed(zero)), "0");
    assert_eq!(to_text(trimmed(parse(b"-1.500").expect("a decimal"))), "-1.5");
    assert_eq!(to_text(negated(parse(b"-1.500").expect("a decimal"))), "1.500");
}
