//! The numbers whose exact digits are written, which takes long, are few, and every tie is among them.

use super::{Short, digits, may_be_halfway, nearest_even, of_digits, short, to_string};

/// Checks that `x` has the digits that its exact value gives.
fn check(x: f64) {
    let (found, n) = digits(x);
    // The exact value is asked only about digits that end in an odd one.
    let is_even = found.ends_with(['0', '2', '4', '6', '8']);
    assert!(is_even || nearest_even(x, &found, n) == found, "{x:e} gives {found}");
    let k = found.len() as i32;
    let exact = format!("{x:.1100e}");
    let written = exact.split_once('e').expect("an exponent").0.replace('.', "");
    let count = written.trim_end_matches('0').len() as i32;
    assert!(count != k + 1 || may_be_halfway(x, k, n), "{x:e} has {count} digits");
}

/// The next number of splitmix64.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mixed = (*state ^ (*state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

#[test]
fn a_number_that_may_be_halfway_is_never_passed_over() {
    let mut state = 0;
    for _ in 0..5_000 {
        let bits = next(&mut state);
        let any = f64::from_bits(bits >> 1);
        if any.is_finite() && any > 0.0 {
            check(any);
        }
        // Integers and their parts by powers of two, where the ties are.
        for shift in 0..12 {
            check(((bits >> 11) | 1) as f64 / f64::from(1 << shift));
        }
    }
    for x in [5e-324, f64::MIN_POSITIVE, f64::MAX, 9_007_199_254_740_991.0, 9_007_199_254_740_994.0]
    {
        check(x);
    }
}

#[test]
fn the_numbers_that_people_write_need_no_exact_digits() {
    for x in [11.0, 101.0, 1_234_567.0, 9_007_199_254_740_991.0, 0.1, 1.5, 123.456] {
        let (found, n) = digits(x);
        assert!(!may_be_halfway(x, found.len() as i32, n), "{x}");
    }
}

/// Whether `x` has a short text, which has to be the one that its shortest digits give.
fn has_short(x: f64) -> bool {
    let text = short(x);
    let sign = if x < 0.0 { "-" } else { "" };
    if let Some(text) = &text {
        assert_eq!(text.to_string(), format!("{sign}{}", of_digits(x.abs())), "{x:e}");
    }
    text.is_some()
}

#[test]
fn a_short_text_is_the_one_of_the_shortest_digits() {
    let mut state = 7;
    for _ in 0..100_000 {
        let bits = next(&mut state);
        for shift in [11, 20, 40, 54] {
            let whole = ((bits >> shift) | 1) as f64;
            for divisor in [1.0, 2.0, 10.0, 16.0, 100.0, 1e3, 1e4, 1e5] {
                has_short(whole / divisor);
                has_short(-whole / divisor);
                has_short((whole / divisor).next_up());
            }
        }
    }
    let short_ones = [
        1.0,
        -1.0,
        7.0,
        1e15,
        9_007_199_254_740_991.0,
        0.5,
        0.07,
        -0.0001,
        1.005,
        59.95,
        1_234.567_8,
        100.01,
    ];
    assert!(short_ones.into_iter().all(has_short));
    let others = [9_007_199_254_740_992.0, 1e21, 0.1 + 0.2, 1e-5, 1.0 / 3.0, 5e-324, 1e15 + 0.5];
    assert!(!others.into_iter().any(has_short));
}

#[test]
fn a_short_text_keeps_its_zeros_and_its_sign() {
    for (x, text) in
        [(-1.05, "-1.05"), (0.0001, "0.0001"), (20.0, "20"), (-0.0, "0"), (3.007, "3.007")]
    {
        assert_eq!(to_string(x), text);
    }
}

#[test]
fn the_text_of_an_integer_has_all_its_digits() {
    for value in [0, 7, 10, 1_000, i64::MAX, -1, -10, i64::MIN] {
        assert_eq!(Short::integer(value < 0, value.unsigned_abs()).to_string(), value.to_string());
    }
    // The second one is no `f64`.
    for value in [u64::MAX, 9_007_199_254_740_993] {
        assert_eq!(Short::integer(false, value).bytes(), value.to_string().as_bytes());
    }
}

#[test]
fn a_number_that_is_not_finite_has_no_short_text() {
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(short(x).is_none());
    }
    assert_eq!(
        [f64::NAN, f64::INFINITY, f64::NEG_INFINITY].map(to_string),
        ["NaN", "Infinity", "-Infinity"]
    );
}
