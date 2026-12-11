//! `Number::toString` picks, among the shortest digits that read back as the number, the ones closest to it, and of
//! two at the same distance the one whose last digit is even (ECMA-262 §6.1.6.1.20, step 5). The copy took Rust's
//! shortest formatting, which takes the upper one: `1394865425023536.25` came out `…536.3` where the reference engine
//! writes `…536.2`. Found by the 10^7 random doubles of `rt-abi`.

use rt_jsnum::number::to_string;

/// The double that `text` reads as.
fn d(text: &str) -> f64 {
    text.parse().expect("a number")
}

#[test]
fn a_tie_between_two_shortest_candidates_goes_to_the_even_one() {
    assert_eq!(to_string(d("1394865425023536.25")), "1394865425023536.2");
    assert_eq!(to_string(d("-167581363823776.125")), "-167581363823776.12");
    assert_eq!(to_string(d("199336259030200.125")), "199336259030200.12");
}

#[test]
fn the_digits_without_a_tie_stay_as_they_were() {
    assert_eq!(to_string(d("0.1")), "0.1");
    assert_eq!(to_string(d("1394865425023536.5")), "1394865425023536.5");
    assert_eq!(to_string(d("1394865425023536.75")), "1394865425023536.8");
    assert_eq!(to_string(d("123.456")), "123.456");
    assert_eq!(to_string(5e-324), "5e-324");
}
