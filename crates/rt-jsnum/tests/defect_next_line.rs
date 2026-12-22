//! U+0085 is white space for Unicode and not for ECMAScript (ECMA-262 §12.2), whose white space is the category `Zs`,
//! four control characters, U+FEFF and the line terminators. The copy took Rust's `char::is_whitespace`, so
//! `Number("\u00851")` was 1 where the reference engine gives `NaN`. Found by the table of string methods of `rt-abi`.

use rt_jsnum::number::{is_space, parse, parse_float};

#[test]
fn the_next_line_character_is_no_white_space() {
    assert!(!is_space('\u{85}'));
    assert!(parse("\u{85}1").is_nan() && parse_float("\u{85}1").is_nan());
}

#[test]
fn the_white_space_of_ecmascript_is() {
    for c in "\t\n\u{b}\u{c}\r \u{a0}\u{1680}\u{2000}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}".chars() {
        assert!(is_space(c), "{c:?}");
        assert_eq!(parse(&format!("{c}1{c}")).to_bits(), 1_f64.to_bits());
    }
}
