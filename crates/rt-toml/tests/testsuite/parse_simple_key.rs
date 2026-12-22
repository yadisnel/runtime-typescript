use rt_toml::Source;
use rt_toml::parser::*;

#[track_caller]
fn t(input: &str, expected: &str) {
    dbg!(input);
    let mut actual = crate::EventResults::new(input);

    let doc = Source::new(input);
    let tokens = doc.lex().into_vec();
    parse_simple_key(&tokens, &mut actual.events, &mut actual.errors);

    actual.validate(expected);
}

#[test]
fn simple_key_empty() {
    t(
        "",
        include_str!("../snapshots/testsuite__parse_simple_key__simple_key_empty.txt"),
    );
}

#[test]
fn simple_key_unquoted_ascii() {
    t(
        "a",
        include_str!("../snapshots/testsuite__parse_simple_key__simple_key_unquoted_ascii.txt"),
    );
}

#[test]
fn simple_key_string() {
    t(
        r#""hello\n ""#,
        include_str!("../snapshots/testsuite__parse_simple_key__simple_key_string.txt"),
    );
}

#[test]
fn simple_key_string_literal() {
    t(
        r"'hello\n '",
        include_str!("../snapshots/testsuite__parse_simple_key__simple_key_string_literal.txt"),
    );
}
