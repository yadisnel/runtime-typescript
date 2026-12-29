#![cfg_attr(coverage, coverage(off))]

use super::*;
use crate::hpack::{Encoder, Field};
use crate::http2::{PREFACE, Protocol, code, flag, kind};
use crate::server::Settings;

const LENGTH: u64 = 100_000;

fn h1(requests: &str) -> Conn {
    let mut c = Conn::new(Some(Protocol::Http1), Settings::default(), 0);
    c.feed(requests.replace('|', " HTTP/1.1\r\nHost: h\r\n\r\n").as_bytes(), 0);
    c
}

/// A connection of HTTP/2 with the requests `methods` on the streams 1, 3…, whose client takes `window` bytes of each.
fn h2(methods: &[&str], window: u32) -> Conn {
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    let mut bytes = PREFACE.to_vec();
    let mut setting = vec![0, 4];
    setting.extend(window.to_be_bytes());
    frame(&mut bytes, kind::SETTINGS, 0, 0, &setting);
    let mut encoder = Encoder::default();
    for (at, method) in (0..).zip(methods) {
        let fields =
            [(":method", *method), (":scheme", "http"), (":path", "/"), (":authority", "h")];
        let block = encoder.encode(&fields.map(|(name, value)| Field::new(name, value)));
        frame(&mut bytes, kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1 + 2 * at, &block);
    }
    c.feed(&bytes, 0);
    c.take_output();
    c
}

fn frame(out: &mut Vec<u8>, kind: u8, flags: u8, stream: u32, payload: &[u8]) {
    out.extend(&u32::try_from(payload.len()).expect("a frame").to_be_bytes()[1..]);
    out.extend([kind, flags]);
    out.extend(stream.to_be_bytes());
    out.extend(payload);
}

/// The frames of an output: the kind, the flags, the stream and the length of each one.
fn frames(mut bytes: &[u8]) -> Vec<(u8, u8, u32, usize)> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let length =
            usize::from(bytes[0]) << 16 | usize::from(bytes[1]) << 8 | usize::from(bytes[2]);
        let stream = u32::from_be_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
        out.push((bytes[3], bytes[4], stream, length));
        bytes = &bytes[9 + length..];
    }
    out
}

fn text(c: &mut Conn) -> String {
    String::from_utf8(c.take_output()).expect("a text")
}

#[test]
fn a_body_apart_of_http1_waits_for_its_turn_and_holds_the_next_answers() {
    let mut c = h1("GET /a|GET /b|GET /c|");
    assert!(c.respond_apart(2, 200, &[("X-A".to_owned(), "1".to_owned())], LENGTH));
    c.respond_apart(3, 200, &[], 5);
    assert_eq!((c.part(), c.take_output()), (None, Vec::new()));
    c.respond_apart(1, 200, &[], 0);
    // The fields go before the bytes.
    assert_eq!(c.part(), None);
    let out = text(&mut c);
    let second = format!("HTTP/1.1 200 OK\r\nX-A: 1\r\nContent-Length: {LENGTH}\r\n\r\n");
    assert_eq!(out, format!("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n{second}"));
    let whole = Part { id: 2, offset: 0, length: LENGTH, is_raw: true };
    assert_eq!(c.part(), Some(whole));
    c.written(2, 40);
    assert_eq!(c.part(), Some(Part { offset: 40, length: LENGTH - 40, ..whole }));
    c.written(2, LENGTH - 40);
    assert_eq!(text(&mut c), "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n");
    c.written(3, 5);
    assert_eq!((c.part(), c.is_closed()), (None, false));
}

#[test]
fn an_answer_without_body_asks_for_nothing() {
    let mut c = h1("HEAD /a|GET /b|");
    assert!(!c.respond_apart(1, 200, &[], LENGTH));
    assert!(text(&mut c).contains(&format!("Content-Length: {LENGTH}\r\n")));
    assert_eq!(c.part(), None);
    assert!(!c.respond_apart(2, 304, &[], LENGTH));
    assert!(text(&mut c).starts_with("HTTP/1.1 304 "));
    assert_eq!(c.part(), None);
    // An answer that began, or that nobody waits for, is not given again.
    assert!(!c.respond_apart(2, 200, &[], LENGTH));
    c.written(9, 1);
    assert_eq!((c.part(), c.take_output()), (None, Vec::new()));

    let mut c = h2(&["HEAD", "GET"], 1000);
    assert!(!c.respond_apart(1, 200, &[], LENGTH));
    assert!(!c.respond_apart(3, 200, &[], 0));
    assert_eq!(c.part(), None);
    let ends = flag::END_HEADERS | flag::END_STREAM;
    let out: Vec<_> = frames(&c.take_output())
        .into_iter()
        .map(|(kind, flags, id, _)| (kind, flags, id))
        .collect();
    assert_eq!(out, [(kind::HEADERS, ends, 1), (kind::HEADERS, ends, 3)]);
}

#[test]
fn http2_asks_for_more_when_the_client_has_taken_what_there_was() {
    let mut c = h2(&["GET", "GET"], 60_000);
    assert!(c.respond_apart(1, 200, &[], LENGTH));
    assert!(c.respond_apart(3, 200, &[], 10));
    let first = c.part().expect("a part");
    assert_eq!(first, Part { id: 1, offset: 0, length: PIECE, is_raw: false });
    c.give(1, &vec![7; 65_536]);
    // The other stream has its turn, and the first one waits for its client.
    assert_eq!(c.part(), Some(Part { id: 3, offset: 0, length: 10, is_raw: false }));
    c.give(3, &[8; 10]);
    assert_eq!(c.part(), None);
    let data: Vec<_> =
        frames(&c.take_output()).into_iter().filter(|frame| frame.0 == kind::DATA).collect();
    let sent: usize = data.iter().filter(|frame| frame.2 == 1).map(|frame| frame.3).sum();
    assert_eq!((sent, data.last()), (60_000, Some(&(kind::DATA, flag::END_STREAM, 3, 10))));

    let mut more = Vec::new();
    frame(&mut more, kind::WINDOW_UPDATE, 0, 1, &60_000_u32.to_be_bytes());
    frame(&mut more, kind::WINDOW_UPDATE, 0, 0, &200_000_u32.to_be_bytes());
    c.feed(&more, 1);
    let rest = Part { id: 1, offset: PIECE, length: LENGTH - PIECE, is_raw: false };
    assert_eq!(c.part(), Some(rest));
    c.give(1, &vec![7; usize::try_from(LENGTH - PIECE).expect("a length")]);
    let last = *frames(&c.take_output()).last().expect("a frame");
    assert_eq!((last.0, last.1, last.2), (kind::DATA, flag::END_STREAM, 1));
    assert_eq!(c.part(), None);
    c.give(1, &[1]);
    assert!(c.take_output().is_empty(), "nobody waits for it");
}

#[test]
fn a_client_that_leaves_is_asked_for_nothing_more() {
    let mut c = h2(&["GET"], 60_000);
    c.respond_apart(1, 200, &[], LENGTH);
    let mut reset = Vec::new();
    frame(&mut reset, kind::RST_STREAM, 0, 1, &code::CANCEL.to_be_bytes());
    c.feed(&reset, 1);
    assert_eq!(c.part(), None);
}

#[test]
fn a_body_that_ends_before_its_length_is_seen_by_the_client() {
    let mut c = h2(&["GET", "GET"], 60_000);
    c.respond_apart(1, 200, &[], LENGTH);
    c.take_output();
    c.cut(1);
    c.cut(1);
    assert_eq!(frames(&c.take_output()), [(kind::RST_STREAM, 0, 1, 4)]);
    assert_eq!((c.part(), c.is_closed()), (None, false));

    let mut c = h1("GET /a|GET /b|");
    c.respond_apart(1, 200, &[], LENGTH);
    c.cut(9);
    assert!(!c.is_closed());
    c.take_output();
    c.written(1, 7);
    c.cut(1);
    assert_eq!((c.part(), c.is_closed()), (None, true));
}

#[test]
fn a_stream_of_http1_takes_more_once_its_bytes_are_written() {
    let mut c = h1("GET /a|HEAD /b|");
    c.start_stream(1, 200, &[]);
    c.start_stream(2, 200, &[]);
    assert_eq!((c.takes_more(1), c.takes_more(2), c.takes_more(3)), (Some(false), None, None));
    c.take_output();
    assert_eq!(c.takes_more(1), Some(true));
    c.stream(1, b"x");
    assert_eq!(c.takes_more(1), Some(false));
    c.take_output();
    c.end_stream(1);
    assert_eq!(c.takes_more(1), None);
}

#[test]
fn a_stream_of_http2_takes_more_once_the_client_has_room() {
    let mut c = h2(&["GET", "HEAD"], 10);
    c.start_stream(1, 200, &[]);
    c.start_stream(3, 200, &[]);
    c.take_output();
    assert_eq!((c.takes_more(1), c.takes_more(3), c.takes_more(5)), (Some(true), None, None));
    c.stream(1, &[0; 15]);
    c.take_output();
    assert_eq!(c.takes_more(1), Some(false));
    let mut update = Vec::new();
    frame(&mut update, kind::WINDOW_UPDATE, 0, 1, &5_u32.to_be_bytes());
    c.feed(&update, 1);
    c.take_output();
    assert_eq!(c.takes_more(1), Some(true));
    c.cut(1);
    assert_eq!(c.takes_more(1), None);
}
