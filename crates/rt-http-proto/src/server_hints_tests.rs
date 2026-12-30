#![cfg_attr(coverage, coverage(off))]

use super::*;
use crate::hpack::{Decoder, Encoder, Field};
use crate::http2::{PREFACE, Protocol, flag, kind};
use crate::http2_frames::frame;
use crate::server::{Response, Settings};

const STYLE: &str = "</_a/a.css>; rel=preload; as=style";
const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: h\r\n\r\n";

fn conn(protocol: Protocol, bytes: &[u8]) -> Conn {
    let mut c = Conn::new(Some(protocol), Settings::default(), 0);
    assert!(!c.feed(bytes, 0).is_empty());
    c.take_output();
    c
}

fn text(c: &mut Conn) -> String {
    String::from_utf8(c.take_output()).expect("text")
}

fn links() -> Vec<String> {
    vec![STYLE.to_owned(), "a\r\nb: c".to_owned()]
}

fn ok() -> Response {
    Response { status: 200, headers: Vec::new(), body: b"x".to_vec() }
}

#[test]
fn http1_gets_the_links_before_its_answer() {
    let mut c = conn(Protocol::Http1, GET);
    c.hint(1, &links());
    assert_eq!(text(&mut c), format!("HTTP/1.1 103 Early Hints\r\nlink: {STYLE}\r\n\r\n"));
    c.respond(1, &ok());
    assert!(text(&mut c).starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(!c.is_closed());
    c.hint(1, &links());
    assert_eq!(text(&mut c), "", "the request is over");
}

#[test]
fn http1_keeps_the_order_of_the_requests() {
    let mut c = conn(Protocol::Http1, &[GET, GET].concat());
    c.hint(2, &links());
    assert_eq!(text(&mut c), "");
    c.respond(1, &ok());
    let out = text(&mut c);
    assert!(
        out.starts_with("HTTP/1.1 200 OK") && out.contains("xHTTP/1.1 103 Early Hints"),
        "{out}"
    );
}

#[test]
fn some_clients_are_not_told() {
    let mut c = conn(Protocol::Http1, b"GET / HTTP/1.0\r\nHost: h\r\n\r\n");
    c.hint(1, &links());
    assert_eq!(text(&mut c), "");
    let mut c = conn(Protocol::Http1, GET);
    c.hint(1, &[]);
    c.start_stream(1, 200, &[]);
    c.take_output();
    c.hint(1, &links());
    assert_eq!(text(&mut c), "", "the answer has begun");
}

#[test]
fn a_large_body_goes_on_after_the_links() {
    let mut c =
        Conn::new(Some(Protocol::Http1), Settings { holds_large: true, ..Settings::default() }, 0);
    let length = Settings::default().http1.max_body + 1;
    let head = format!("POST / HTTP/1.1\r\nHost: h\r\nContent-Length: {length}\r\n\r\n");
    assert!(!c.feed(head.as_bytes(), 0).is_empty());
    c.hint(1, &links());
    assert!(text(&mut c).starts_with("HTTP/1.1 103 "));
    assert!(!c.is_closed());
}

#[test]
fn http2_gets_them_in_fields_that_end_nothing() {
    let fields = [(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "h")];
    let block = Encoder::new().encode(&fields.map(|(name, value)| Field::new(name, value)));
    let mut bytes = PREFACE.to_vec();
    frame(&mut bytes, kind::SETTINGS, 0, 0, &[]);
    frame(&mut bytes, kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1, &block);
    let mut c = conn(Protocol::Http2, &bytes);
    c.hint(1, &links());
    let out = c.take_output();
    assert_eq!(out[3..9], [kind::HEADERS, flag::END_HEADERS, 0, 0, 0, 1]);
    let found = Decoder::new(4096, 1 << 14).decode(&out[9..]).expect("the fields");
    assert_eq!(found, [Field::new(":status", "103"), Field::new(LINK, STYLE)]);
    c.respond(1, &ok());
    assert!(!c.take_output().is_empty());
    c.hint(1, &links());
    assert!(c.take_output().is_empty(), "the answer has gone");
}
