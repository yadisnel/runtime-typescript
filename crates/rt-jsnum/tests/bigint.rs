//! The `BigInt` values of the copy against the reference engine: `tests/data/bigint.tsv`, written by
//! `tests/data/bigint.mjs` with the pinned Node.js, has 5,500 results of arithmetic, division by zero, bitwise
//! operators in two's complement, shifts both ways, powers, `asUintN`, `asIntN`, `toString(radix)`, the conversions
//! to and from `Number` and parsing; each must be the same here, the thrown errors included.

use rt_jsnum::bigint::BigInt;

fn big(text: &str) -> BigInt {
    BigInt::parse(text).unwrap_or_else(|| panic!("not a BigInt: {text}"))
}

/// The result of `op` on `a` and `b`, written as the generator writes it.
fn compute(op: &str, a: &str, b: &str) -> String {
    let text =
        |v: Option<BigInt>, error: &str| v.map_or_else(|| error.to_owned(), |v| v.to_string());
    let small = |t: &str| t.parse::<u64>().expect("a small count");
    match op {
        "add" => big(a).add(&big(b)).to_string(),
        "sub" => big(a).sub(&big(b)).to_string(),
        "mul" => big(a).mul(&big(b)).to_string(),
        "div" => text(big(a).div_rem(&big(b)).map(|(q, _)| q), "RangeError"),
        "rem" => text(big(a).div_rem(&big(b)).map(|(_, r)| r), "RangeError"),
        "and" => big(a).and(&big(b)).to_string(),
        "or" => big(a).or(&big(b)).to_string(),
        "xor" => big(a).xor(&big(b)).to_string(),
        "not" => big(a).not().to_string(),
        "cmp" => (big(a).cmp(&big(b)) as i8).to_string(),
        "shl" => text(big(a).shift_left(&big(b)), "RangeError"),
        "shr" => text(big(a).shift_left(&big(b).neg()), "RangeError"),
        // A negative exponent is a RangeError.
        "pow" => b
            .parse::<u64>()
            .map_or_else(|_| "RangeError".to_owned(), |e| text(big(a).pow(e), "RangeError")),
        "asUintN" => big(a).as_uint_n(small(b)).to_string(),
        "asIntN" => big(a).as_int_n(small(b)).to_string(),
        "toString" => big(a).to_string_radix(u32::try_from(small(b)).expect("a radix")),
        "toNumber" => {
            let n = big(a).to_f64();
            if n.is_finite() {
                text(BigInt::from_f64(n), "RangeError")
            } else {
                rt_jsnum::number::to_string(n)
            }
        }
        "parse" => text(BigInt::parse(&format!("  {a}  ")), "SyntaxError"),
        "fromNumber" => text(BigInt::from_f64(a.parse().expect("a number")), "RangeError"),
        "parseText" => {
            let quoted = a.trim_matches('"');
            text(BigInt::parse(quoted), "SyntaxError")
        }
        other => panic!("unknown operation {other}"),
    }
}

#[test]
fn every_operation_matches_the_reference_engine() {
    let mut failures = Vec::new();
    let mut cases = 0;
    for line in include_str!("data/bigint.tsv").lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, a, b, expected] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let got = compute(op, a, b);
        if got != *expected {
            failures.push(format!("{op}({a}, {b}): expected {expected}, got {got}"));
        }
        cases += 1;
    }
    assert!(cases > 5000, "{cases} cases");
    assert!(
        failures.is_empty(),
        "{} of {cases} differ:\n{}",
        failures.len(),
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}
