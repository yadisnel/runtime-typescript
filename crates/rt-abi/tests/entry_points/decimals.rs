//! The functions on `decimal` values (022 FR-004) as compiled code calls them: by their words, with the errors thrown.

use rt_abi::decimal::Decimal;
use rt_abi::decimal_entry::{
    Words, rt_decimal_add, rt_decimal_compare, rt_decimal_divide, rt_decimal_from_long, rt_decimal_from_number,
    rt_decimal_multiply, rt_decimal_negate, rt_decimal_parse, rt_decimal_remainder, rt_decimal_round, rt_decimal_scale,
    rt_decimal_to_long, rt_decimal_to_number, rt_decimal_to_string, rt_decimal_with_scale,
};

use crate::common::Core;
use crate::values::{HEAP, code, string, text};

const LOW_WORD: u128 = (1 << 64) - 1;
const HALF_EVEN: i32 = 0;
const FLOOR: i32 = 6;
const AS_MANY_AS_FIT: i32 = -1;

fn made(coefficient: i64, scale: u32) -> Words {
    let value = Decimal::new(coefficient < 0, coefficient.unsigned_abs().into(), scale).expect("a decimal");
    let [first, second] = [value.to_bits(), value.to_bits() >> 64].map(|bits| (bits & LOW_WORD) as u64);
    Words { first, second }
}

fn digits(value: Words) -> String {
    // SAFETY: the words of a value.
    let shown = unsafe { rt_decimal_to_string(value.first, value.second, HEAP) };
    String::from_utf8(text(shown)).expect("digits")
}

#[test]
fn a_decimal_crosses_as_its_two_words() {
    let _core = Core::start();
    let (a, b) = (made(110, 2), made(-20, 1));
    // SAFETY: the words of values, and a text that the runtime made.
    unsafe {
        assert_eq!(rt_decimal_add(a.first, a.second, b.first, b.second), made(-90, 2));
        // A result whose first word is 0 is no error.
        assert_eq!(rt_decimal_add(a.first, a.second, made(-110, 2).first, made(-110, 2).second), made(0, 2));
        assert_eq!(rt_decimal_multiply(a.first, a.second, b.first, b.second), made(-2200, 3));
        assert_eq!(rt_decimal_remainder(a.first, a.second, b.first, b.second), made(110, 2));
        assert_eq!(rt_decimal_divide(a.first, a.second, b.first, b.second, 1, HALF_EVEN), made(-6, 1));
        assert_eq!(rt_decimal_divide(a.first, a.second, b.first, b.second, AS_MANY_AS_FIT, HALF_EVEN), made(-55, 2));
        assert_eq!(rt_decimal_round(b.first, b.second, 0, FLOOR), made(-2, 0));
        assert_eq!(rt_decimal_with_scale(b.first, b.second, 3), made(-2000, 3));
        assert_eq!(rt_decimal_from_number(0.125, 2, HALF_EVEN), made(12, 2));
        assert_eq!(rt_decimal_parse(string("-2.0", HEAP)), b);
        assert_eq!(rt_decimal_to_long(b.first, b.second, HALF_EVEN), -2);
        assert_eq!(rt_decimal_to_long(0, 0, HALF_EVEN), 0);
    }
    assert_eq!(rt_decimal_negate(b.first, b.second), made(20, 1));
    assert_eq!(rt_decimal_from_long(i64::MIN), made(i64::MIN, 0));
    assert_eq!(rt_decimal_compare(a.first, a.second, b.first, b.second), 1);
    assert_eq!(rt_decimal_scale(a.first, a.second), 2);
    assert_eq!(rt_decimal_to_number(a.first, a.second).to_bits(), 1.1f64.to_bits());
    assert_eq!([a, b].map(digits), ["1.10", "-2.0"]);
}

#[test]
fn an_operation_with_no_result_throws_its_code() {
    let _core = Core::start();
    let (one, zero, large) = (made(1, 0), made(0, 0), made(i64::MAX, 0));
    // SAFETY: the words of values, and texts that the runtime made; the failures throw inside a `catch`.
    unsafe {
        let divided = || rt_decimal_divide(one.first, one.second, zero.first, zero.second, 0, HALF_EVEN);
        assert_eq!(code(divided), "ERR_DIV_ZERO");
        assert_eq!(code(|| rt_decimal_remainder(one.first, one.second, 0, 0)), "ERR_DIV_ZERO");
        let multiplied = || rt_decimal_multiply(large.first, large.second, large.first, large.second);
        assert_eq!(code(multiplied), "ERR_DECIMAL_RANGE");
        let most = rt_decimal_parse(string("9999999999999999999999999999", HEAP));
        assert_eq!(code(|| rt_decimal_add(most.first, most.second, one.first, one.second)), "ERR_DECIMAL_RANGE");
        assert_eq!(code(|| rt_decimal_round(one.first, one.second, 29, HALF_EVEN)), "ERR_DECIMAL_RANGE");
        assert_eq!(code(|| rt_decimal_with_scale(one.first, one.second, -1)), "ERR_DECIMAL_RANGE");
        assert_eq!(code(|| rt_decimal_from_number(f64::NAN, 0, HALF_EVEN)), "ERR_NOT_FINITE");
        assert_eq!(code(|| rt_decimal_parse(string("one", HEAP))), "ERR_NUM_PARSE");
        assert_eq!(code(|| rt_decimal_to_long(most.first, most.second, HALF_EVEN)), "ERR_INT_RANGE");
    }
}
