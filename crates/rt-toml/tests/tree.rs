//! What a document gives and what is wrong with it, with the places in the text.

use rt_toml::tree::{Error, Item, Value, parse};

fn errors(text: &str) -> Vec<(String, &str)> {
    let found = parse(text).expect_err("a wrong document");
    found
        .into_iter()
        .map(|Error { message, span }| (message, &text[span]))
        .collect()
}

fn only(text: &str) -> (String, &str) {
    let mut found = errors(text);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn keys_and_values_know_where_they_are() {
    let text = "[server]\n\"port\" = 80 # http\nhosts = [\n  \"a\",\n]\n";
    let root = parse(text).expect("a document");
    let (key, server) = root.iter().next().expect("the table");
    assert_eq!(
        (
            key.name.as_str(),
            &text[key.span.clone()],
            &text[server.span.clone()]
        ),
        ("server", "server", "server]")
    );
    let Value::Table(server) = &server.value else {
        panic!("a table")
    };
    let (key, port) = server.iter().next().expect("the port");
    assert_eq!(
        (key.name.as_str(), &text[key.span.clone()]),
        ("port", "\"port\"")
    );
    assert_eq!(
        (&port.value, &text[port.span.clone()]),
        (&Value::Integer(80), "80")
    );
    let hosts = server.get("hosts").expect("the hosts");
    assert_eq!(&text[hosts.span.clone()], "[\n  \"a\",\n]");
    assert!(server.get("none").is_none());
    assert!(!server.is_empty());
    assert!(parse("").expect("a document").is_empty());
}

#[test]
fn every_kind_of_value_has_a_name() {
    let root = parse("a = \"\"\nb = 1\nc = 1.5\nd = true\ne = 07:32\nf = []\ng = {}\n")
        .expect("a document");
    let kinds: Vec<&str> = root
        .iter()
        .map(|(_, Item { value, .. })| value.kind())
        .collect();
    assert_eq!(
        kinds,
        [
            "a string",
            "an integer",
            "a float",
            "a boolean",
            "a date or a time",
            "an array",
            "a table"
        ]
    );
}

#[test]
fn what_a_later_line_may_not_extend_is_an_error_at_its_key() {
    let twice = "this key is set twice".to_owned();
    assert_eq!(only("a = 1\na = 2\n"), (twice, "a"));
    assert_eq!(
        only("[t]\n[t]\n"),
        ("this table is defined twice".to_owned(), "t")
    );
    assert_eq!(
        only("a = 1\n[a.b]\n"),
        ("this key is not a table".to_owned(), "a")
    );
    assert_eq!(
        only("a = 1\na.b = 2\n"),
        ("this key is not a table".to_owned(), "a")
    );
    assert_eq!(
        only("a = {}\n[a.b]\n"),
        ("an inline table cannot be extended".to_owned(), "a")
    );
    assert_eq!(
        only("a = [1]\n[[a]]\n"),
        ("this table is defined twice".to_owned(), "a")
    );
    assert_eq!(
        only("a = [1]\n[a.b]\n"),
        ("an array of values cannot be extended".to_owned(), "a")
    );
    let elsewhere = "this table is defined elsewhere and a dotted key cannot extend it".to_owned();
    assert_eq!(only("[a.b]\nx = 1\n[a]\nb.y = 2\n"), (elsewhere, "b"));
}

#[test]
fn a_value_out_of_its_range_is_an_error_at_the_value() {
    let wrong = |message: &str| message.to_owned();
    assert_eq!(
        only("a = 9223372036854775808\n"),
        (
            wrong("this number does not fit in 64 bits"),
            "9223372036854775808"
        )
    );
    assert_eq!(
        only("a = 2023-02-30\n"),
        (wrong("this date or time does not exist"), "2023-02-30")
    );
}

#[test]
fn a_syntax_error_says_what_was_expected() {
    let (message, _) = only("a = \n");
    assert!(message.contains("expected"), "{message}");
    let nested = format!("a = {}1{}\n", "[".repeat(200), "]".repeat(200));
    assert!(!errors(&nested).is_empty(), "arrays nest up to a limit");
    let found = errors("a = 1 b\nc = @\n");
    assert!(found.len() >= 2, "{found:?}");
}
