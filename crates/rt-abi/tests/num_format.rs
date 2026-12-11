//! The number formatting of 004 FR-009 against the reference engine: `tests/data/num_format.tsv`, written by
//! `tests/data/num_format.mjs` with the pinned Node.js, has the result of every operation on the edge values (zeros,
//! NaN, the infinities, the extremes of `f64`, subnormals, ties, powers of ten), and each must be the same here.

use rt_abi::num_format::{
    RangeError, integer_to_string, to_exponential, to_fixed, to_int32, to_precision, to_radix, to_string, to_uint32,
    unsigned_to_string,
};

/// The result of `op` with `arg` on `x`, as the reference engine writes it (`RangeError` for a thrown one).
fn compute(op: &str, arg: &str, x: f64) -> String {
    let number = || arg.parse::<u32>().expect("a numeric argument");
    let or_range = |r: Result<String, RangeError>| r.unwrap_or_else(|_| "RangeError".to_owned());
    match op {
        "toString" => to_string(x),
        "toRadix" => or_range(to_radix(x, number())),
        "toFixed" => or_range(to_fixed(x, number())),
        "toExponential" => or_range(to_exponential(x, if arg.is_empty() { None } else { Some(number()) })),
        "toPrecision" => or_range(to_precision(x, Some(number()))),
        "toInt32" => to_int32(x).to_string(),
        "toUint32" => to_uint32(x).to_string(),
        other => panic!("unknown operation {other}"),
    }
}

#[test]
fn every_edge_case_matches_the_reference_engine() {
    let table = include_str!("data/num_format.tsv");
    let mut failures = Vec::new();
    let mut cases = 0;
    for line in table.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, arg, bits, expected] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let x = f64::from_bits(u64::from_str_radix(bits, 16).expect("hex bits"));
        let got = compute(op, arg, x);
        if got != *expected {
            failures.push(format!("{op}({arg}) of {x:e} [{bits}]: expected {expected}, got {got}"));
        }
        cases += 1;
    }
    assert!(cases > 1800, "{cases} cases");
    assert!(failures.is_empty(), "{} of {cases} differ:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn arguments_out_of_range_are_range_errors() {
    assert!(to_radix(1.0, 1).is_err() && to_radix(1.0, 37).is_err());
    assert!(to_fixed(1.0, 101).is_err());
    assert!(to_exponential(1.0, Some(101)).is_err());
    assert!(to_precision(1.0, Some(0)).is_err() && to_precision(1.0, Some(101)).is_err());
    assert_eq!(to_precision(1.5, None), Ok("1.5".to_owned()));
}

#[test]
fn integer_types_print_their_exact_value() {
    assert_eq!(integer_to_string(i64::MIN), "-9223372036854775808");
    assert_eq!(integer_to_string(i64::MAX), "9223372036854775807");
    assert_eq!(integer_to_string(0), "0");
    assert_eq!(unsigned_to_string(u64::MAX), "18446744073709551615");
    assert_eq!(unsigned_to_string(9_007_199_254_740_993), "9007199254740993");
}
