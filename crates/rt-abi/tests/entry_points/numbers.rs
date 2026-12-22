//! The operators on numbers, with the results of the reference engine.

use rt_abi::number_entry::{rt_number_power, rt_number_remainder, rt_number_to_int32};

const NAN: f64 = f64::NAN;
const INF: f64 = f64::INFINITY;

fn check(operator: &str, f: extern "C" fn(f64, f64) -> f64, cases: &[(f64, f64, f64)]) {
    for (a, b, expected) in cases {
        let result = f(*a, *b);
        let same = result.to_bits() == expected.to_bits() || (result.is_nan() && expected.is_nan());
        assert!(same, "{a} {operator} {b} is {result}, expected {expected}");
    }
}

#[test]
fn the_remainder_has_the_sign_of_the_dividend() {
    let cases = [(5.5, 2.0, 1.5), (-5.0, 3.0, -2.0), (5.0, -3.0, 2.0), (-4.0, 2.0, -0.0), (1.0, 0.0, NAN)];
    check("%", rt_number_remainder, &cases);
    check("%", rt_number_remainder, &[(INF, 2.0, NAN), (2.0, INF, 2.0), (1e308, 3.0, 2.0)]);
}

#[test]
fn the_power_follows_ecmascript() {
    let cases = [(2.0, 10.0, 1024.0), (2.0, -1.0, 0.5), (NAN, 0.0, 1.0), (1.0, NAN, NAN), (-8.0, 1.0 / 3.0, NAN)];
    check("**", rt_number_power, &cases);
    check("**", rt_number_power, &[(1.0, INF, NAN), (-1.0, -INF, NAN), (0.5, INF, 0.0), (-0.0, -3.0, -INF)]);
}

#[test]
fn to_int32_keeps_the_low_bits() {
    let cases = [(4_294_967_297.0, 1), (-2_147_483_649.0, i32::MAX), (1e20, 1_661_992_960), (-1.9, -1), (NAN, 0)];
    for (value, expected) in cases {
        assert_eq!(rt_number_to_int32(value), expected, "{value}");
    }
}
