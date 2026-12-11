//! The number functions of the copy against the reference engine, on the tables of `rt-abi` (004 FR-009, FR-010):
//! `toString`, `toFixed`, `ToInt32` and `ToUint32` on the edge values of `num_format.tsv`, and StringToNumber and
//! `parseFloat` on the edge inputs of `num_parse.tsv`.

use rt_jsnum::number::{parse, parse_float, to_fixed, to_int32, to_string, to_uint32};
use xtask::json::{self, Value};

fn bits(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).expect("hex bits"))
}

#[test]
fn formatting_matches_the_reference_engine() {
    let mut checked = 0;
    for line in include_str!("../../rt-abi/tests/data/num_format.tsv").lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, arg, hex, expected] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let x = bits(hex);
        let got = match *op {
            "toString" => to_string(x),
            "toFixed" if *expected != "RangeError" => to_fixed(x, arg.parse().expect("digits")),
            "toInt32" => to_int32(x).to_string(),
            "toUint32" => to_uint32(x).to_string(),
            _ => continue,
        };
        assert_eq!(got, *expected, "{op}({arg}) of {x:e}");
        checked += 1;
    }
    assert!(checked > 500, "{checked} cases");
}

#[test]
fn parsing_matches_the_reference_engine() {
    let mut checked = 0;
    for line in include_str!("../../rt-abi/tests/data/num_parse.tsv").lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, _, input, hex] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let Ok(Value::String(input)) = json::parse(input) else {
            panic!("not a JSON string: {input}")
        };
        let got = match *op {
            "number" => parse(&input),
            "parseFloat" => parse_float(&input),
            _ => continue,
        };
        let expected = bits(hex);
        assert!(
            got.to_bits() == expected.to_bits() || (got.is_nan() && expected.is_nan()),
            "{op}({input:?}): {got:e}"
        );
        checked += 1;
    }
    assert_eq!(checked, 150, "two operations on each of the 75 inputs");
}
