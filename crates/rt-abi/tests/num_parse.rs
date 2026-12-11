//! The number parsing of 004 FR-010 against the reference engine: `tests/data/num_parse.tsv`, written by
//! `tests/data/num_parse.mjs` with the pinned Node.js, has the result of `Number(s)`, `parseFloat(s)` and
//! `parseInt(s, radix)` on edge inputs (white space of every kind, prefixes, incomplete exponents, overflow,
//! integers past 2^53, other scripts' digits), and each must be the same double here, NaN included.

use rt_abi::num_parse::{parse_float, parse_int, to_number};
use xtask::json::{self, Value};

#[test]
fn every_edge_input_reads_as_the_reference_engine_reads_it() {
    let mut failures = Vec::new();
    let mut cases = 0;
    for line in include_str!("data/num_parse.tsv").lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, radix, input, bits] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let Ok(Value::String(input)) = json::parse(input) else { panic!("not a JSON string: {input}") };
        let expected = f64::from_bits(u64::from_str_radix(bits, 16).expect("hex bits"));
        let got = match *op {
            "number" => to_number(&input),
            "parseFloat" => parse_float(&input),
            "parseInt" => parse_int(&input, radix.parse().expect("a radix")),
            other => panic!("unknown operation {other}"),
        };
        let same = got.to_bits() == expected.to_bits() || (got.is_nan() && expected.is_nan());
        if !same {
            failures.push(format!("{op}({input:?}, {radix}): expected {expected:e}, got {got:e}"));
        }
        cases += 1;
    }
    assert!(cases > 700, "{cases} cases");
    assert!(failures.is_empty(), "{} of {cases} differ:\n{}", failures.len(), failures.join("\n"));
}
