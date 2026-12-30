//! The numbers whose exact digits are written, which takes long, are few, and every tie is among them.

use super::{digits, may_be_halfway, nearest_even};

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
