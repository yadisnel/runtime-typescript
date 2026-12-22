//! The messages of the protocol as they travel, right and wrong.

use rt_json_core::{Value, parse};
use rt_lsp::message::{ErrorCode, Message, notification, read, success, write};

fn json(text: &str) -> Value {
    parse(text.as_bytes()).expect("JSON")
}

#[test]
fn messages_follow_each_other_in_the_input() {
    let mut wire = Vec::new();
    write(&mut wire, &notification("initialized", json("{}"))).expect("a message");
    write(&mut wire, &success(1_i64.into(), "año".into())).expect("a message");
    let mut input = &wire[..];
    let first = read(&mut input).expect("the input").expect("a message");
    assert_eq!(Message::parse(&first), Ok(Message::Notification { method: "initialized".into(), params: json("{}") }));
    let second = read(&mut input).expect("the input").expect("a message");
    assert_eq!(String::from_utf8_lossy(&second), r#"{"jsonrpc":"2.0","id":1,"result":"año"}"#);
    assert_eq!(Message::parse(&second), Ok(Message::Response));
    assert_eq!(read(&mut input).expect("the input"), None);
}

#[test]
fn other_headers_are_skipped_and_the_name_of_the_length_has_any_case() {
    let mut input = &b"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length: 2\r\n\r\n{}"[..];
    assert_eq!(read(&mut input).expect("the input").as_deref(), Some(&b"{}"[..]));
}

#[test]
fn input_that_is_not_the_protocol_is_an_error() {
    let long = format!("X: {}\r\n\r\n", "a".repeat(9 << 10));
    let wrong = ["\r\n", "Content-Length: many\r\n\r\n", "Content-Length: 99999999999\r\n\r\n", "X: 1\r\n", &long];
    for text in wrong {
        assert!(read(&mut text.as_bytes()).is_err(), "{text:.40}");
    }
    let cut = read(&mut &b"Content-Length: 9\r\n\r\n{}"[..]);
    assert_eq!(cut.expect_err("a short message").kind(), std::io::ErrorKind::UnexpectedEof);
}

#[test]
fn a_text_that_is_not_a_message_has_its_answer() {
    let cases = [
        ("{", "null", ErrorCode::Parse),
        (r#"{"id":4,"method":"a"}"#, "4", ErrorCode::InvalidRequest),
        (r#"{"jsonrpc":"2.0","id":"x"}"#, "\"x\"", ErrorCode::InvalidRequest),
        (r#"{"jsonrpc":"2.0","id":[1],"method":"a"}"#, "null", ErrorCode::InvalidRequest),
    ];
    for (text, id, code) in cases {
        let answer = Message::parse(text.as_bytes()).expect_err("not a message");
        assert_eq!(answer.get("id"), Some(&json(id)), "{text}");
        assert_eq!(answer.get("error").and_then(|e| e.get("code")), Some(&code.number().into()), "{text}");
    }
}

#[test]
fn a_request_has_its_id_and_its_parameters() {
    let request = Message::parse(br#"{"jsonrpc":"2.0","id":"a-1","method":"shutdown"}"#);
    let expected = Message::Request { id: "a-1".into(), method: "shutdown".into(), params: Value::Null };
    assert_eq!(request, Ok(expected));
}
