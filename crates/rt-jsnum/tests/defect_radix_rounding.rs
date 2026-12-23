//! `ToNumber` of a text with a radix prefix rounds the whole number once (ECMA-262 §7.1.4.1.1). The copy rounded after
//! each digit, so a text with more than the 53 bits of a double could end one unit away.

use rt_jsnum::bigint::BigInt;
use rt_jsnum::number::parse;

#[test]
fn a_text_with_more_bits_than_a_double_is_rounded_once() {
    // A tie goes to the even one, and anything after the tie goes up.
    assert_eq!(parse("0x20000000000001"), 9_007_199_254_740_992.0);
    assert_eq!(parse("0x100000000000008"), 72_057_594_037_927_936.0);
    assert_eq!(parse("0x1000000000000080"), 1_152_921_504_606_846_976.0);
    assert_eq!(parse("0x1000000000000081"), 1_152_921_504_606_847_232.0);
    assert_eq!(parse("0x10000000000000800000000001"), 2f64.powi(100) + 2f64.powi(48));
    assert_eq!(parse("0x10000000000000800000000000"), 2f64.powi(100));
}

#[test]
fn every_length_gives_what_the_whole_number_gives() {
    let digits = "1f00c0f7ffffffffffffe80000000000100000000000000000000000000000000000000017";
    for end in 1..=digits.len() {
        let text = format!("0x{}", &digits[..end]);
        let whole = BigInt::parse(&text).expect("a whole number").to_f64();
        assert_eq!(parse(&text).to_bits(), whole.to_bits(), "{text}");
    }
    assert_eq!(parse(&format!("0b1{}1", "0".repeat(53))), 2f64.powi(54));
    assert_eq!(parse(&format!("0b1{}11", "0".repeat(52))), 2f64.powi(54) + 4.0);
    assert_eq!(parse("0o777777777777777777777"), 2f64.powi(63));
}

#[test]
fn a_text_over_the_largest_double_is_infinite_and_one_with_another_sign_is_not_a_number() {
    assert_eq!(parse(&format!("0x1{}", "0".repeat(255))), 2f64.powi(1020));
    assert_eq!(parse(&format!("0x1{}", "0".repeat(256))), f64::INFINITY);
    assert_eq!(parse(&format!("0xf{}", "f".repeat(255))), f64::INFINITY);
    assert_eq!(parse(&format!("0x{}1", "0".repeat(400))), 1.0);
    for text in ["0x", "0b2", "0o8", "0x1g", "0x-1", "-0x1"] {
        assert!(parse(text).is_nan(), "{text}");
    }
}
