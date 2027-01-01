//! The requests whose body passes the limit of the connection: the server says how much of each one it takes.

#![cfg_attr(coverage, coverage(off))]

use super::*;
use crate::hpack::{Encoder, Field};
use crate::http2::{PREFACE, flag, kind};

#[path = "server_parts_tests.rs"]
mod in_parts;

/// The limit of the connection in these tests.
const LIMIT: usize = 4;

fn conn(protocol: Protocol) -> Conn {
    let settings = Settings {
        http1: crate::http1::Limits { max_body: LIMIT, ..SERVER_LIMITS },
        http2: http2::Settings { max_body: LIMIT, ..http2::Settings::default() },
        holds_large: true,
        ..Settings::default()
    };
    let mut c = Conn::new(Some(protocol), settings, 0);
    c.take_output();
    c
}

fn head(extra: &str) -> Vec<u8> {
    format!("POST /up HTTP/1.1\r\nHost: h\r\n{extra}\r\n\r\n").into_bytes()
}

/// The id of the only request in `found`, which is a large one without its body.
fn large(found: &[Incoming]) -> u32 {
    let [Incoming::Large { id, request }] = found else {
        panic!("not a large request: {found:?}");
    };
    assert_eq!((request.method.as_str(), request.target.as_str()), ("POST", "/up"));
    assert!(request.body.is_empty());
    *id
}

fn body(id: u32, bytes: &[u8]) -> Vec<Incoming> {
    vec![Incoming::Body { id, body: Ok(bytes.to_vec()) }]
}

fn too_large(id: u32) -> Vec<Incoming> {
    vec![Incoming::Body { id, body: Err(413) }]
}

fn answer(status: u16) -> Response {
    Response { status, headers: Vec::new(), body: Vec::new() }
}

fn text(c: &mut Conn) -> String {
    let parts = std::iter::repeat_with(|| c.take_output()).take_while(|part| !part.is_empty());
    String::from_utf8(parts.flatten().collect()).expect("a text")
}

#[test]
fn a_body_with_its_length_arrives_after_the_server_takes_it() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Content-Length: 6");
    bytes.extend(b"abc");
    let id = large(&c.feed(&bytes, 0));
    assert!(!c.wants_read());
    assert_eq!(c.allow(id, 6, 1), []);
    assert!(c.wants_read());
    // The next request is read as any other, after the answer to this one.
    let mut rest = b"def".to_vec();
    rest.extend(b"GET /next HTTP/1.1\r\nHost: h\r\n\r\n");
    let found = c.feed(&rest, 2);
    assert_eq!(found, body(id, b"abcdef"));
    c.respond(id, answer(200));
    let found = c.feed(b"", 2);
    assert!(matches!(&found[..], [Incoming::Request { id: 2, .. }]), "{found:?}");
    c.respond(2, answer(204));
    let out = text(&mut c);
    assert!(out.starts_with("HTTP/1.1 200 OK") && out.contains("HTTP/1.1 204"), "{out}");
    assert!(!c.is_closed());
}

#[test]
fn a_body_that_is_here_comes_when_the_server_takes_it() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Content-Length: 5");
    bytes.extend(b"abcde");
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow(id, 5, 0), body(id, b"abcde"));
    // It is taken once.
    assert_eq!(c.allow(id, 9, 0), []);
}

#[test]
fn a_body_in_chunks_is_large_when_it_passes_the_limit() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Transfer-Encoding: chunked");
    bytes.extend(b"3\r\nabc\r\n");
    assert_eq!(c.feed(&bytes, 0), []);
    let id = large(&c.feed(b"3\r\nde", 0));
    assert_eq!(c.allow(id, 6, 0), []);
    assert_eq!(c.feed(b"f\r\n0\r\n\r\n", 0), body(id, b"abcdef"));
    c.respond(id, answer(200));
    assert!(!c.is_closed());
    // The server took six bytes, and the chunks bring seven.
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Transfer-Encoding: chunked");
    bytes.extend(b"5\r\nabcde\r\n");
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow(id, 6, 0), []);
    assert_eq!(c.feed(b"2\r\nfg\r\n0\r\n\r\n", 0), too_large(id));
    c.respond(id, answer(413));
    assert!(text(&mut c).contains("Connection: close"));
    assert!(c.is_closed());
}

#[test]
fn a_body_longer_than_what_the_server_takes_is_refused_before_it_arrives() {
    for framing in ["Content-Length: 7", "Transfer-Encoding: chunked"] {
        let mut c = conn(Protocol::Http1);
        let mut bytes = head(framing);
        if framing.starts_with("Transfer") {
            bytes.extend(b"7\r\n");
        }
        let id = large(&c.feed(&bytes, 0));
        assert_eq!(c.allow(id, 6, 0), too_large(id), "{framing}");
        c.respond(id, answer(413));
        assert!(text(&mut c).starts_with("HTTP/1.1 413"));
        assert!(c.is_closed());
    }
}

#[test]
fn a_broken_chunk_of_a_large_body_gives_its_status() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Transfer-Encoding: chunked");
    bytes.extend(b"5\r\nabcde\r\n");
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow(id, 60, 0), []);
    assert_eq!(c.feed(b"zz\r\n", 0), [Incoming::Body { id, body: Err(400) }]);
}

#[test]
fn a_client_that_waits_for_100_gets_it_only_when_the_server_takes_the_body() {
    let mut c = conn(Protocol::Http1);
    let id = large(&c.feed(&head("Content-Length: 5\r\nExpect: 100-continue"), 0));
    assert_eq!(text(&mut c), "");
    assert_eq!(c.allow(id, 5, 0), []);
    assert_eq!(text(&mut c), "HTTP/1.1 100 Continue\r\n\r\n");
    assert_eq!(c.feed(b"abcde", 0), body(id, b"abcde"));
    // One that is answered first never gets it.
    let mut c = conn(Protocol::Http1);
    let id = large(&c.feed(&head("Content-Length: 5\r\nExpect: 100-continue"), 0));
    c.respond(id, answer(401));
    let out = text(&mut c);
    assert!(out.starts_with("HTTP/1.1 401") && !out.contains("100 Continue"), "{out}");
}

#[test]
fn an_answer_before_the_body_closes_the_connection() {
    let mut c = conn(Protocol::Http1);
    let id = large(&c.feed(&head("Content-Length: 5"), 0));
    c.respond(id, answer(200));
    let out = text(&mut c);
    assert!(out.contains("Connection: close"), "{out}");
    assert!(c.is_closed());
    assert_eq!(c.allow(id, 5, 0), []);
}

#[test]
fn without_holding_a_large_body_is_refused() {
    let settings = Settings {
        http1: crate::http1::Limits { max_body: LIMIT, ..SERVER_LIMITS },
        ..Settings::default()
    };
    let mut c = Conn::new(Some(Protocol::Http1), settings, 0);
    assert_eq!(c.feed(&head("Content-Length: 5"), 0), []);
    assert!(text(&mut c).starts_with("HTTP/1.1 413"));
    assert!(c.is_closed());
    let mut c = Conn::new(None, settings, 0);
    assert_eq!(c.allow(1, 5, 0), []);
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("a test frame is small");
    let mut out = length.to_be_bytes()[1..].to_vec();
    out.extend_from_slice(&[kind, flags]);
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// The start of a connection of HTTP/2 with a `POST` on the stream 1.
fn post(extra: &[(&str, &str)]) -> Vec<u8> {
    let fields = [(":method", "POST"), (":scheme", "http"), (":path", "/up"), (":authority", "h")];
    let fields: Vec<Field> =
        fields.iter().chain(extra).map(|(name, value)| Field::new(*name, *value)).collect();
    let mut out = PREFACE.to_vec();
    out.extend(frame(kind::SETTINGS, 0, 0, &[]));
    out.extend(frame(kind::HEADERS, flag::END_HEADERS, 1, &Encoder::new().encode(&fields)));
    out
}

/// The kinds of the frames that `c` writes on the stream 1.
fn written(c: &mut Conn) -> Vec<u8> {
    let (bytes, mut at, mut out) = (c.take_output(), 0, Vec::new());
    while at < bytes.len() {
        let length = u32::from_be_bytes([0, bytes[at], bytes[at + 1], bytes[at + 2]]) as usize;
        if bytes[at + 8] == 1 {
            out.push(bytes[at + 3]);
        }
        at += 9 + length;
    }
    out
}

#[test]
fn http2_gives_no_more_window_until_the_server_takes_the_body() {
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&post(&[("content-length", "8")]), 0));
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"abcde"), 0), []);
    assert_eq!(written(&mut c), []);
    assert_eq!(c.allow(id, 8, 0), []);
    assert_eq!(written(&mut c), [kind::WINDOW_UPDATE]);
    // It gives each piece its window again.
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"f"), 0), []);
    assert_eq!(written(&mut c), [kind::WINDOW_UPDATE]);
    assert_eq!(c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"gh"), 0), body(id, b"abcdefgh"));
    c.respond(id, answer(204));
    assert_eq!(written(&mut c), [kind::HEADERS]);
}

#[test]
fn http2_finds_a_large_body_without_its_length_while_it_arrives() {
    let mut c = conn(Protocol::Http2);
    let mut bytes = post(&[]);
    bytes.extend(frame(kind::DATA, 0, 1, b"abc"));
    assert_eq!(c.feed(&bytes, 0), []);
    let id = large(&c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"def"), 0));
    assert_eq!(c.allow(id, 6, 0), body(id, b"abcdef"));
    assert_eq!(c.allow(id, 6, 0), []);
    assert_eq!(c.allow(99, 6, 0), []);
}

#[test]
fn http2_refuses_what_passes_the_limit_of_the_server() {
    // By its length.
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&post(&[("content-length", "8")]), 0));
    assert_eq!(c.allow(id, 7, 0), too_large(id));
    // By what is here.
    let mut c = conn(Protocol::Http2);
    let mut bytes = post(&[]);
    bytes.extend(frame(kind::DATA, 0, 1, b"abcdef"));
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow(id, 5, 0), too_large(id));
    // By what comes later, whose rest is dropped.
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow(id, 7, 0), []);
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"gh"), 0), too_large(id));
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"ij"), 0), []);
    c.respond(id, answer(413));
    assert!(!c.is_closed());
}

#[test]
fn a_chunk_of_any_size_counts_against_the_limit() {
    for size in ["7", "fffffffffffffffe", "ffffffffffffffff", "fffffffffffffffffffffffff"] {
        for in_parts in [false, true] {
            let mut c = conn(Protocol::Http1);
            let mut bytes = head("Transfer-Encoding: chunked");
            bytes.extend(format!("1\r\na\r\n{size}\r\n").into_bytes());
            let id = large(&c.feed(&bytes, 0));
            let found = if in_parts { c.allow_parts(id, 6, 0) } else { c.allow(id, 6, 0) };
            assert_eq!(found, too_large(id), "{size}");
        }
    }
}

#[test]
fn http2_sends_100_when_the_server_takes_the_body() {
    let mut c = conn(Protocol::Http2);
    let found = c.feed(&post(&[("content-length", "5"), ("expect", "100-continue")]), 0);
    let id = large(&found);
    assert_eq!(written(&mut c), []);
    assert_eq!(c.allow(id, 5, 0), []);
    assert_eq!(written(&mut c), [kind::HEADERS]);
    assert_eq!(c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"abcde"), 0), body(id, b"abcde"));
}

#[test]
fn http2_cancels_a_large_request_that_its_client_resets() {
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&post(&[("content-length", "5")]), 0));
    let reset = frame(kind::RST_STREAM, 0, 1, &8_u32.to_be_bytes());
    assert_eq!(c.feed(&reset, 0), [Incoming::Cancelled { id }]);
    assert_eq!(c.allow(id, 5, 0), []);
}
