#![cfg_attr(coverage, coverage(off))]

use super::*;
use crate::hpack::{Encoder, Field};
use crate::http1::ResponseReader;
use crate::http2::{PREFACE, flag, kind};

fn h1() -> Conn {
    Conn::new(Some(Protocol::Http1), Settings::default(), 0)
}

fn ok(body: &str) -> Response {
    Response { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() }
}

fn ids(found: &[Incoming]) -> Vec<u32> {
    found
        .iter()
        .map(|i| match i {
            Incoming::Request { id, .. }
            | Incoming::Large { id, .. }
            | Incoming::Body { id, .. }
            | Incoming::Cancelled { id } => *id,
        })
        .collect()
}

/// The first answer in `bytes`.
fn first(bytes: &[u8]) -> crate::http1::Response {
    let mut r = ResponseReader::new(crate::http1::Limits::default());
    r.feed(bytes).expect("a response").expect("whole")
}

#[test]
fn http1_answers_go_out_in_the_order_of_their_requests() {
    let mut c = h1();
    let found = c.feed(b"GET /a HTTP/1.1\r\nHost: h\r\n\r\nGET /b HTTP/1.1\r\nHost: h\r\n\r\n", 5);
    assert_eq!(ids(&found), [1, 2]);
    c.respond(2, ok("b"));
    assert!(c.take_output().is_empty());
    c.respond(1, ok("a"));
    let out = String::from_utf8(c.take_output()).expect("from_utf8 succeeds");
    assert!(out.starts_with("HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\na"), "{out}");
    assert!(out.ends_with("\r\n\r\nb"), "{out}");
    assert_eq!(out.matches("HTTP/1.1").count(), 2);
    assert!(!c.is_closed());
    // An id it no longer has is ignored.
    c.respond(9, ok("x"));
    assert!(c.take_output().is_empty());
}

#[test]
fn the_text_of_the_status_is_the_one_given_or_the_usual_one() {
    for (reason, line) in [
        ("Fine", "HTTP/1.1 200 Fine\r\n"),
        ("", "HTTP/1.1 200 OK\r\n"),
        ("a\r\nSet-Cookie: x", "HTTP/1.1 200 OK\r\n"),
    ] {
        let mut c = h1();
        c.feed(b"GET / HTTP/1.1\r\nHost: h\r\n\r\n", 0);
        c.respond_with_reason(1, ok(""), reason);
        let out = String::from_utf8(c.take_output()).expect("from_utf8 succeeds");
        assert!(out.starts_with(line), "{out}");
    }
}

/// RFC 9110, section 5.5.
#[test]
fn a_field_of_http1_has_a_character_for_each_byte() {
    let mut c = h1();
    let found = c.feed(b"GET / HTTP/1.1\r\nHost: h\r\nx: \xe9\r\nx: \xc3\xa9\r\n\r\n", 0);
    let [Incoming::Request { request, .. }] = &found[..] else { panic!("{found:?}") };
    let headers = ["\u{e9}", "\u{c3}\u{a9}"].map(|value| ("x".to_owned(), value.to_owned()));
    assert_eq!(request.headers[1..], headers);
    c.respond(1, Response { headers: headers.to_vec(), ..ok("") });
    let out = c.take_output();
    assert!(out.windows(13).any(|part| part == b"x: \xe9\r\nx: \xc3\xa9\r\n"), "{out:?}");
    assert_eq!(first(&out).headers[..2], headers);
    let request = headers
        .into_iter()
        .fold(Request::new("GET", "/"), |request, (name, value)| request.header(&name, &value));
    let sent = request.header("Host", "h").encode().expect("a right request");
    assert!(sent.windows(13).any(|part| part == b"x: \xe9\r\nx: \xc3\xa9\r\n"), "{sent:?}");
}

/// RFC 9110, sections 7.8 and 15.5.22.
#[test]
fn an_answer_that_offers_another_protocol_says_that_it_is_of_the_connection() {
    for (fields, connection) in
        [("", "Connection: upgrade"), ("Connection: close\r\n", "Connection: close, upgrade")]
    {
        let mut c = h1();
        c.feed(format!("GET / HTTP/1.1\r\nHost: h\r\n{fields}\r\n").as_bytes(), 0);
        c.respond(1, Response { status: 426, headers: self::fields(), body: Vec::new() });
        let out = String::from_utf8(c.take_output()).expect("a text");
        assert!(out.lines().any(|line| line == connection), "{out}");
    }
}

#[test]
fn http1_connections_close_when_asked_or_refused() {
    let mut c = h1();
    let found =
        c.feed(b"GET / HTTP/1.1\r\nHost: h\r\nConnection: close\r\n\r\nGET /no HTTP/1.1\r\n", 0);
    assert_eq!(ids(&found), [1]);
    assert!(!c.is_closed());
    c.respond(1, ok(""));
    let out = String::from_utf8(c.take_output()).expect("from_utf8 succeeds");
    assert!(out.contains("Connection: close"), "{out}");
    assert!(c.is_closed());
    assert_eq!(c.feed(b"more", 1), []);
    // A request without Host: 400 with its problem document, then the connection closes.
    let mut c = h1();
    assert_eq!(c.feed(b"GET / HTTP/1.1\r\n\r\n", 0), []);
    let out = c.take_output();
    let r = first(&out);
    assert_eq!(r.status, 400);
    assert_eq!(r.header("content-type"), Some(PROBLEM_JSON));
    assert_eq!(r.body, b"{\"type\":\"about:blank\",\"title\":\"Bad Request\",\"status\":400}");
    assert!(c.is_closed());
}

#[test]
fn http1_streams_go_in_chunks() {
    let mut c = h1();
    c.feed(b"GET /s HTTP/1.1\r\nHost: h\r\n\r\n", 0);
    c.start_stream(1, 200, &[("Content-Type".into(), "text/event-stream".into())]);
    c.stream(1, b"data: 1\n\n");
    c.stream(1, b"");
    c.end_stream(1);
    let out = c.take_output();
    let r = first(&out);
    assert_eq!(r.body, b"data: 1\n\n");
    // A stream not started takes no data.
    c.stream(7, b"x");
    c.end_stream(7);
    c.start_stream(7, 200, &[]);
    assert!(c.take_output().is_empty());
}

#[test]
fn deadlines_follow_partial_fields_and_idle_time() {
    let mut c = h1();
    assert_eq!(c.deadline_ms(), limits::IDLE_TIMEOUT_MS);
    c.feed(b"GET / HTTP/1.1\r\n", 1_000);
    assert_eq!(c.deadline_ms(), 1_000 + limits::HEADER_TIMEOUT_MS);
    c.feed(b"Host: h", 3_000);
    assert_eq!(c.deadline_ms(), 1_000 + limits::HEADER_TIMEOUT_MS);
    c.feed(b"\r\n\r\n", 4_000);
    assert_eq!(c.deadline_ms(), 4_000 + limits::IDLE_TIMEOUT_MS);
    c.touch(9_000);
    assert_eq!(c.deadline_ms(), 9_000 + limits::IDLE_TIMEOUT_MS);
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let len = u32::try_from(payload.len()).expect("a test frame is small");
    let mut out = len.to_be_bytes()[1..].to_vec();
    out.extend_from_slice(&[kind, flags]);
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn h2_hello(path: &str) -> Vec<u8> {
    let block = Encoder::new().encode(&[
        Field::new(":method", "GET"),
        Field::new(":scheme", "http"),
        Field::new(":path", path),
    ]);
    let mut b = PREFACE.to_vec();
    b.extend(frame(kind::SETTINGS, 0, 0, &[]));
    b.extend(frame(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1, &block));
    b
}

#[test]
fn without_tls_the_first_bytes_choose_the_protocol() {
    let mut c = Conn::new(None, Settings::default(), 0);
    assert_eq!(c.protocol(), None);
    let hello = h2_hello("/x");
    assert_eq!(c.feed(&hello[..5], 0), []);
    assert_eq!(c.protocol(), None);
    let found = c.feed(&hello[5..], 0);
    assert_eq!(c.protocol(), Some(Protocol::Http2));
    assert_eq!(ids(&found), [1]);
    c.take_output();
    c.respond(1, ok("x"));
    assert!(c.take_output().ends_with(&frame(kind::DATA, flag::END_STREAM, 1, b"x")));
    let mut c = Conn::new(None, Settings::default(), 0);
    let found = c.feed(b"GET / HTTP/1.1\r\nHost: h\r\n\r\n", 0);
    assert_eq!((c.protocol(), ids(&found)), (Some(Protocol::Http1), vec![1]));
    let mut c = Conn::new(None, Settings::default(), 0);
    c.close();
    assert!(c.is_closed());
}

#[test]
fn http2_streams_resets_refusals_and_goaway() {
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    assert!(!c.take_output().is_empty());
    let found = c.feed(&h2_hello("/s"), 0);
    assert_eq!(ids(&found), [1]);
    c.take_output();
    c.start_stream(1, 200, &[]);
    c.stream(1, b"data: a\n\n");
    c.end_stream(1);
    let out = c.take_output();
    assert!(out.ends_with(&frame(kind::DATA, flag::END_STREAM, 1, b"")), "{out:?}");
    // A reset cancels the request.
    let block = Encoder::new().encode(&[
        Field::new(":method", "POST"),
        Field::new(":scheme", "http"),
        Field::new(":path", "/p"),
    ]);
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    let mut b = PREFACE.to_vec();
    b.extend(frame(kind::SETTINGS, 0, 0, &[]));
    b.extend(frame(kind::HEADERS, flag::END_HEADERS, 1, &block));
    b.extend(frame(kind::RST_STREAM, 0, 1, &8u32.to_be_bytes()));
    assert_eq!(c.feed(&b, 0), [Incoming::Cancelled { id: 1 }]);
    // A body past its limit is answered here with 413.
    let settings = Settings {
        http2: http2::Settings { max_body: 1, ..http2::Settings::default() },
        ..Settings::default()
    };
    let mut c = Conn::new(Some(Protocol::Http2), settings, 0);
    c.take_output();
    let mut b = PREFACE.to_vec();
    b.extend(frame(kind::SETTINGS, 0, 0, &[]));
    b.extend(frame(kind::HEADERS, flag::END_HEADERS, 1, &block));
    b.extend(frame(kind::DATA, flag::END_STREAM, 1, b"xy"));
    assert_eq!(c.feed(&b, 0), []);
    let out = c.take_output();
    assert!(out.windows(9).any(|w| w == b"\"status\":"), "{out:?}");
    // A broken connection closes; a GOAWAY of the server ends it.
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    c.feed(b"GET / HTTP/1.1\r\n\r\n", 0);
    assert!(c.is_closed());
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    c.take_output();
    c.close();
    assert!(c.is_closed());
    assert_eq!(c.take_output()[3], kind::GOAWAY);
}

#[test]
fn problems_name_their_status() {
    let p = Response::problem(429);
    assert_eq!(
        p.body,
        b"{\"type\":\"about:blank\",\"title\":\"Too Many Requests\",\"status\":429}"
    );
}

#[test]
fn an_answer_waits_for_its_client_from_when_it_is_given() {
    let mut c = Conn::new(None, Settings::default(), 0);
    let mut hello = h2_hello("/");
    // No window for the answers.
    hello.extend(frame(0x4, 0, 0, &[0, 4, 0, 0, 0, 0]));
    assert_eq!(ids(&c.feed(&hello, 1_000)), [1]);
    // The program is slow, and the client says nothing in between.
    c.set_time(40_000);
    c.respond(1, ok("hello"));
    c.touch(50_000);
    assert_eq!(c.expire(39_999 + limits::IDLE_TIMEOUT_MS), []);
    let cancelled = c.expire(40_000 + limits::IDLE_TIMEOUT_MS);
    assert!(matches!(cancelled[..], [Incoming::Cancelled { id: 1 }]), "{cancelled:?}");
    let mut c = h1();
    c.set_time(1);
    assert_eq!(c.deadline_ms(), limits::IDLE_TIMEOUT_MS);
}

#[test]
fn time_ends_the_streams_that_nobody_reads_and_the_idle_connections() {
    let mut c = Conn::new(None, Settings::default(), 0);
    let mut hello = h2_hello("/");
    // No window for the answers.
    hello.extend(frame(0x4, 0, 0, &[0, 4, 0, 0, 0, 0]));
    assert_eq!(ids(&c.feed(&hello, 1_000)), [1]);
    c.respond(1, ok("hello"));
    c.touch(50_000);
    assert_eq!(c.deadline_ms(), 1_000 + limits::IDLE_TIMEOUT_MS);
    assert_eq!(c.expire(limits::IDLE_TIMEOUT_MS), []);
    let cancelled = c.expire(1_000 + limits::IDLE_TIMEOUT_MS);
    assert!(matches!(cancelled[..], [Incoming::Cancelled { id: 1 }]), "{cancelled:?}");
    assert!(!c.is_closed());
    assert_eq!(c.deadline_ms(), 50_000 + limits::IDLE_TIMEOUT_MS);
    c.expire(50_000 + limits::IDLE_TIMEOUT_MS);
    assert!(c.is_closed());
    let mut c = h1();
    assert_eq!((c.expire(limits::IDLE_TIMEOUT_MS - 1), c.is_closed()), (vec![], false));
    c.expire(limits::IDLE_TIMEOUT_MS);
    assert!(c.is_closed());
}

#[test]
fn a_connection_says_which_abuse_ended_it() {
    let mut c = Conn::new(None, Settings::default(), 0);
    c.feed(&h2_hello("/"), 0);
    assert_eq!(c.abuse(), None);
    c.feed(&frame(0x6, 0, 0, &[0; 8]).repeat(11), 0);
    assert_eq!((c.abuse(), c.is_closed()), (Some(http2::Abuse::Pings), true));
    assert_eq!(h1().abuse(), None);
}

const UPGRADE: &[u8] =
    b"GET /ws HTTP/1.1\r\nHost: h\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n";

fn fields() -> Vec<(String, String)> {
    vec![("Upgrade".to_owned(), "websocket".to_owned())]
}

#[test]
fn a_connection_of_http1_speaks_another_protocol_after_its_answer() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(UPGRADE, 0)), [1]);
    assert!(!c.is_switched());
    assert!(c.switch(1, &fields()));
    assert!(c.is_switched());
    assert_eq!(c.protocol(), None);
    c.send(b"\x81\x00");
    assert_eq!(
        c.take_output(),
        b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n\x81\x00"
    );
    // What comes is of the other protocol, and nothing of it is late.
    assert_eq!(c.feed(b"GET / HTTP/1.1\r\n", 5), []);
    assert_eq!(c.feed(b"\r\n", 6), []);
    assert_eq!(c.take_received(), b"GET / HTTP/1.1\r\n\r\n");
    assert!(c.take_received().is_empty());
    assert_eq!(c.deadline_ms(), u64::MAX);
    assert_eq!(c.expire(u64::MAX), []);
    assert!(c.wants_read() && !c.is_closed());
    c.close();
    assert!(!c.wants_read() && c.is_closed());
}

#[test]
fn what_came_with_the_request_is_of_the_other_protocol() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[UPGRADE, b"\x89\x00"].concat(), 0)), [1]);
    assert!(c.switch(1, &fields()));
    assert_eq!(c.take_received(), b"\x89\x00");
}

#[test]
fn a_connection_that_owes_other_answers_does_not_switch() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[UPGRADE, UPGRADE].concat(), 0)), [1, 2]);
    assert!(!c.switch(1, &fields()) && !c.switch(2, &fields()));
    c.respond(1, ok(""));
    assert!(!c.switch(1, &fields()) && c.switch(2, &fields()));
    // Bytes for another protocol need one, and so does an answer that began.
    let mut c = h1();
    c.send(b"x");
    assert!(c.take_output().is_empty() && c.take_received().is_empty());
    c.feed(UPGRADE, 0);
    c.start_stream(1, 200, &[]);
    assert!(!c.switch(1, &fields()));
}

#[test]
fn only_http1_1_switches() {
    let mut c = h1();
    c.feed(b"GET / HTTP/1.0\r\nConnection: keep-alive\r\n\r\n", 0);
    assert!(!c.switch(1, &fields()));
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    assert!(!c.switch(1, &fields()));
}

const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: h\r\n\r\n";

fn text(c: &mut Conn) -> String {
    String::from_utf8(c.take_output()).expect("a text")
}

#[test]
fn the_last_answer_that_a_client_waits_for_says_that_the_connection_ends() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[GET, GET].concat(), 0)), [1, 2]);
    c.drain();
    c.drain();
    assert!(!c.is_idle() && !c.wants_read());
    assert_eq!(c.feed(GET, 1), []);
    c.respond(1, ok("a"));
    assert!(!text(&mut c).contains("Connection: close"));
    assert!(!c.is_closed());
    c.respond(2, ok("b"));
    assert!(text(&mut c).contains("Connection: close"));
    assert!(c.is_closed());
}

#[test]
fn a_request_that_is_arriving_is_the_last_one() {
    let (head, body) =
        (&b"POST / HTTP/1.1\r\nHost: h\r\nContent-Length: 2\r\n\r\n"[..], &b"ab"[..]);
    for cut in [5, head.len(), head.len() + 1] {
        let whole = [head, body, GET].concat();
        let mut c = h1();
        assert_eq!(c.feed(&whole[..cut], 0), []);
        assert!(!c.is_idle());
        c.drain();
        assert!(!c.is_closed());
        assert_eq!(ids(&c.feed(&whole[cut..], 1)), [1]);
        c.respond(1, ok(""));
        assert!(text(&mut c).contains("Connection: close") && c.is_closed());
    }
}

#[test]
fn a_connection_that_waits_ends_with_its_next_request() {
    for mut c in [h1(), Conn::new(None, Settings::default(), 0)] {
        assert!(c.is_idle());
        c.drain();
        assert!(c.is_idle() && !c.is_closed() && c.wants_read());
        assert_eq!(ids(&c.feed(GET, 1)), [1]);
        assert!(!c.is_idle());
        c.respond(1, ok(""));
        assert!(text(&mut c).contains("Connection: close") && c.is_closed());
    }
}

#[test]
fn a_stream_that_began_ends_the_connection_when_it_ends() {
    let mut c = h1();
    c.feed(GET, 0);
    c.start_stream(1, 200, &[]);
    c.drain();
    c.stream(1, b"a");
    assert!(!c.is_closed());
    c.end_stream(1);
    assert!(c.is_closed());
}

/// The fields of a `GET` as HTTP/2 writes them.
fn stream(id: u32) -> Vec<u8> {
    let fields = [(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "h")];
    let block = Encoder::new().encode(&fields.map(|(name, value)| Field::new(name, value)));
    frame(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, id, &block)
}

/// The kinds of the frames in `bytes`.
fn kinds(mut bytes: &[u8]) -> Vec<u8> {
    let mut found = Vec::new();
    while let [a, b, c, kind, rest @ ..] = bytes {
        let length = usize::from(*a) << 16 | usize::from(*b) << 8 | usize::from(*c);
        found.push(*kind);
        bytes = &rest[5 + length..];
    }
    found
}

#[test]
fn a_connection_of_http2_says_goodbye_and_ends_with_its_streams() {
    let hello = [PREFACE, &frame(kind::SETTINGS, 0, 0, &[])].concat();
    // Before the first stream, there is no last one to name.
    for drains_first in [false, true] {
        let mut c = Conn::new(None, Settings::default(), 0);
        c.feed(&hello, 0);
        assert!(c.is_idle());
        c.take_output();
        if drains_first {
            c.drain();
            assert!(c.take_output().is_empty() && !c.is_closed());
        }
        assert_eq!(ids(&c.feed(&stream(1), 0)), [1]);
        c.drain();
        assert!(!c.is_idle() && !c.is_closed());
        assert_eq!(kinds(&c.take_output()), [kind::GOAWAY], "{drains_first}");
        assert_eq!(c.feed(&stream(3), 0), []);
        c.respond(1, ok(""));
        assert!(c.is_idle() && c.is_closed());
    }
}

#[test]
fn a_client_that_does_not_read_its_answers_gets_no_more_of_them() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(GET, 0)), [1]);
    c.respond(1, ok(&"~".repeat(limits::MAX_OUTPUT)));
    assert!(!c.wants_read());
    // What had arrived waits too, and it is not the client who is late.
    assert_eq!(c.feed(&[GET, GET].concat(), 1), []);
    assert_eq!(c.deadline_ms(), 1 + limits::IDLE_TIMEOUT_MS);
    // The head goes first, and the body still waits.
    assert!(c.take_output().starts_with(b"HTTP/1.1 200 OK"));
    assert!(!c.wants_read());
    assert_eq!(c.take_output().len(), limits::MAX_OUTPUT);
    assert!(c.wants_read());
    assert_eq!(ids(&c.feed(&[], 2)), [2, 3]);
}

#[test]
fn a_connection_of_http2_waits_for_a_client_that_does_not_read() {
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    let hello = [PREFACE, &frame(kind::SETTINGS, 0, 0, &[]), &stream(1)].concat();
    assert_eq!(ids(&c.feed(&hello, 0)), [1]);
    // No window holds the fields of an answer.
    let headers = vec![("x".to_owned(), "~".repeat(limits::MAX_OUTPUT))];
    c.respond(1, Response { status: 200, headers, body: Vec::new() });
    assert!(!c.wants_read());
    while !c.take_output().is_empty() {}
    assert!(c.wants_read());
}
