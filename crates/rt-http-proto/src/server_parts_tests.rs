//! The large bodies that the server takes in parts, while they come.

use super::*;
use crate::server::parts::PART;

#[test]
fn the_parts_of_a_body_come_before_its_end() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Content-Length: 9");
    bytes.extend(b"abc");
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.take_part(id), b"");
    assert_eq!(c.allow_parts(id, 9, 0), []);
    assert_eq!(c.take_part(id), b"abc");
    assert_eq!(c.take_part(id), b"");
    assert_eq!(c.feed(b"de", 0), []);
    assert_eq!(c.feed(b"f", 0), []);
    assert_eq!(c.take_part(id), b"def");
    assert_eq!(c.take_part(id + 1), b"");
    // The end comes with what nobody has taken.
    assert_eq!(c.feed(b"ghi", 0), body(id, b"ghi"));
    assert_eq!(c.take_part(id), b"");
    c.respond(id, answer(200));
    assert!(!c.is_closed());
}

#[test]
fn the_client_waits_while_nobody_takes_the_parts() {
    let mut c = conn(Protocol::Http1);
    let length = 3 * PART;
    let id = large(&c.feed(&head(&format!("Content-Length: {length}")), 0));
    assert_eq!(c.allow_parts(id, length, 0), []);
    assert_eq!(c.feed(&vec![1; PART - 1], 0), []);
    assert!(c.wants_read());
    assert_eq!(c.feed(&[1], 0), []);
    assert!(!c.wants_read());
    assert_eq!(c.take_part(id).len(), PART);
    assert!(c.wants_read());
    // A body that the server takes whole goes on without a pause.
    let mut c = conn(Protocol::Http1);
    let id = large(&c.feed(&head(&format!("Content-Length: {length}")), 0));
    assert_eq!(c.allow(id, length, 0), []);
    assert_eq!(c.feed(&vec![1; 2 * PART], 0), []);
    assert!(c.wants_read());
}

#[test]
fn the_limit_counts_the_parts_that_the_server_has() {
    let mut c = conn(Protocol::Http1);
    let mut bytes = head("Transfer-Encoding: chunked");
    bytes.extend(b"5\r\nabcde\r\n");
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow_parts(id, 8, 0), []);
    assert_eq!(c.take_part(id), b"abcde");
    assert_eq!(c.feed(b"3\r\nfgh\r\n", 0), []);
    assert_eq!(c.take_part(id), b"fgh");
    assert_eq!(c.feed(b"1\r\ni\r\n0\r\n\r\n", 0), too_large(id));
    // The next request starts from nothing.
    let mut c = conn(Protocol::Http1);
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow_parts(id, 5, 0), []);
    assert_eq!(c.take_part(id), b"abcde");
    assert_eq!(c.feed(b"0\r\n\r\n", 0), body(id, b""));
    c.respond(id, answer(200));
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow_parts(id, 5, 0), []);
    assert_eq!(c.feed(b"0\r\n\r\n", 0), body(id, b"abcde"));
}

#[test]
fn http2_gives_the_window_back_when_the_server_takes_the_part() {
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&post(&[("content-length", "8")]), 0));
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"abcde"), 0), []);
    assert_eq!(c.allow_parts(id, 8, 0), []);
    assert_eq!(written(&mut c), []);
    assert_eq!(c.take_part(id), b"abcde");
    assert_eq!(written(&mut c), [kind::WINDOW_UPDATE]);
    assert_eq!(c.take_part(id), b"");
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"f"), 0), []);
    assert_eq!(written(&mut c), []);
    assert_eq!(c.take_part(id), b"f");
    assert_eq!(written(&mut c), [kind::WINDOW_UPDATE]);
    assert_eq!(c.take_part(99), b"");
    assert_eq!(c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"gh"), 0), body(id, b"gh"));
    assert_eq!(c.take_part(id), b"");
}

#[test]
fn http2_counts_the_parts_in_the_limit_and_in_the_length() {
    let mut c = conn(Protocol::Http2);
    let mut bytes = post(&[]);
    bytes.extend(frame(kind::DATA, 0, 1, b"abcdef"));
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow_parts(id, 7, 0), []);
    assert_eq!(c.take_part(id), b"abcdef");
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"gh"), 0), too_large(id));
    // A body that ends before its length resets its stream.
    let mut c = conn(Protocol::Http2);
    let id = large(&c.feed(&post(&[("content-length", "8")]), 0));
    assert_eq!(c.allow_parts(id, 8, 0), []);
    assert_eq!(c.feed(&frame(kind::DATA, 0, 1, b"abcde"), 0), []);
    assert_eq!(c.take_part(id), b"abcde");
    let found = c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"f"), 0);
    assert_eq!(found, [Incoming::Cancelled { id }]);
}

#[test]
fn a_connection_that_has_not_begun_has_no_parts() {
    let mut c = Conn::new(None, Settings::default(), 0);
    assert_eq!(c.allow_parts(1, 5, 0), []);
    assert_eq!(c.take_part(1), b"");
}

/// A connection whose server takes the requests to `/up` before their body.
fn early(protocol: Option<Protocol>) -> Conn {
    let mut c = match protocol {
        Some(protocol) => conn(protocol),
        None => Conn::new(None, Settings { holds_large: true, ..Settings::default() }, 0),
    };
    c.hand_early(Early::new(|request| request.target == "/up"));
    c
}

#[test]
fn a_request_may_come_before_a_body_within_the_limit() {
    for protocol in [Some(Protocol::Http1), None] {
        let mut c = early(protocol);
        let mut bytes = head("Content-Length: 3");
        bytes.extend(b"a");
        let id = large(&c.feed(&bytes, 0));
        assert_eq!(c.allow_parts(id, LIMIT, 0), []);
        assert_eq!(c.take_part(id), b"a");
        assert_eq!(c.feed(b"bc", 0), body(id, b"bc"));
        c.respond(id, answer(200));
        // Without a body there is nothing to wait for, and the others come whole.
        let found = c.feed(&head("Content-Length: 0"), 0);
        let [Incoming::Request { id, .. }] = found[..] else { panic!("{found:?}") };
        c.respond(id, answer(200));
        let found = c.feed(b"POST /other HTTP/1.1\r\nHost: h\r\nContent-Length: 1\r\n\r\nx", 0);
        assert!(
            matches!(&found[..], [Incoming::Request { request, .. }] if request.body == b"x"),
            "{found:?}"
        );
    }
    assert_eq!(format!("{:?}", Early::default()), "Early { is_set: false }");
}

#[test]
fn an_early_request_waits_for_its_100_and_keeps_its_limit() {
    let mut c = early(Some(Protocol::Http1));
    let id = large(&c.feed(&head("Content-Length: 3\r\nExpect: 100-continue"), 0));
    assert_eq!(text(&mut c), "");
    assert_eq!(c.allow_parts(id, LIMIT, 0), []);
    assert_eq!(text(&mut c), "HTTP/1.1 100 Continue\r\n\r\n");
    let mut c = early(Some(Protocol::Http1));
    let id = large(&c.feed(&head("Content-Length: 5"), 0));
    assert_eq!(c.allow_parts(id, LIMIT, 0), too_large(id));
}

#[test]
fn an_early_request_of_http2_comes_before_its_body() {
    let mut c = early(Some(Protocol::Http2));
    let mut bytes = post(&[]);
    bytes.extend(frame(kind::DATA, 0, 1, b"abc"));
    let id = large(&c.feed(&bytes, 0));
    assert_eq!(c.allow_parts(id, LIMIT, 0), []);
    assert_eq!(c.take_part(id), b"abc");
    assert_eq!(c.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"d"), 0), body(id, b"d"));
}
