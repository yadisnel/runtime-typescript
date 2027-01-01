//! The requests that come before the answers to others.

use super::*;

const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: h\r\n\r\n";
const POST: &[u8] = b"POST / HTTP/1.1\r\nHost: h\r\nContent-Length: 2\r\n\r\nab";

fn h1() -> Conn {
    Conn::new(Some(Protocol::Http1), Settings::default(), 0)
}

fn of(method: &str) -> Vec<u8> {
    format!("{method} / HTTP/1.1\r\nHost: h\r\n\r\n").into_bytes()
}

fn ids(found: &[Incoming]) -> Vec<u32> {
    let id = |incoming: &Incoming| match incoming {
        Incoming::Request { id, .. } => *id,
        other => panic!("{other:?}"),
    };
    found.iter().map(id).collect()
}

fn answer(c: &mut Conn, id: u32) {
    c.respond(id, Response { status: 204, headers: Vec::new(), body: Vec::new() });
}

fn output(c: &mut Conn) -> String {
    let mut all = Vec::new();
    loop {
        let piece = c.take_output();
        if piece.is_empty() {
            return String::from_utf8(all).expect("a text");
        }
        all.extend(piece);
    }
}

#[test]
fn a_request_that_may_change_something_runs_alone() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[GET, GET, POST, GET, GET].concat(), 0)), [1, 2]);
    answer(&mut c, 2);
    assert!(!c.can_go_on());
    assert_eq!(c.feed(&[], 1), []);
    answer(&mut c, 1);
    assert!(c.can_go_on());
    assert_eq!(ids(&c.feed(&[], 2)), [3]);
    assert!(!c.can_go_on());
    answer(&mut c, 3);
    assert!(c.can_go_on());
    assert_eq!(ids(&c.feed(&[], 3)), [4, 5]);
    assert!(!c.can_go_on() && c.wants_read());
}

#[test]
fn only_the_safe_methods_run_at_the_same_time() {
    for method in ["GET", "HEAD", "OPTIONS", "TRACE"] {
        assert_eq!(ids(&h1().feed(&[GET, b"\r\n", &of(method)].concat(), 0)), [1, 2], "{method}");
    }
    for method in ["POST", "PUT", "PATCH", "DELETE", "GETS", "get", "G"] {
        assert_eq!(ids(&h1().feed(&[GET, b"\r\n", &of(method)].concat(), 0)), [1], "{method}");
        assert_eq!(ids(&h1().feed(&[&of(method), GET].concat(), 0)), [1], "{method}");
    }
    // The method comes in pieces.
    let mut c = h1();
    let whole = [GET, &of("HEAD"), &of("PUT")].concat();
    let found: Vec<Incoming> = whole.iter().flat_map(|byte| c.feed(&[*byte], 0)).collect();
    assert_eq!(ids(&found), [1, 2]);
}

#[test]
fn a_connection_reads_while_a_request_waits_for_its_turn() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[POST, &GET[..9]].concat(), 0)), [1]);
    // The server knows so that the client leaves, and it is not the client who is late.
    assert!(c.wants_read());
    assert_eq!(c.deadline_ms(), limits::IDLE_TIMEOUT_MS);
    c.feed(&vec![b'a'; limits::MAX_AHEAD], 1);
    assert!(!c.wants_read() && !c.is_closed());
}

#[test]
fn a_body_that_waits_for_its_turn_is_asked_for_in_it() {
    let head = b"POST / HTTP/1.1\r\nHost: h\r\nExpect: 100-continue\r\nContent-Length: 2\r\n\r\n";
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[GET, head].concat(), 0)), [1]);
    assert_eq!(output(&mut c), "");
    answer(&mut c, 1);
    assert_eq!(c.feed(&[], 1), []);
    assert!(output(&mut c).ends_with("\r\n\r\nHTTP/1.1 100 Continue\r\n\r\n"));
    assert_eq!(ids(&c.feed(b"ab", 2)), [2]);
}

#[test]
fn a_request_that_waits_when_the_server_ends_is_the_last_one() {
    let mut c = h1();
    assert_eq!(ids(&c.feed(&[GET, POST, GET].concat(), 0)), [1]);
    c.drain();
    answer(&mut c, 1);
    assert!(!output(&mut c).contains("Connection: close") && c.can_go_on());
    assert_eq!(ids(&c.feed(&[], 1)), [2]);
    answer(&mut c, 2);
    assert!(output(&mut c).contains("Connection: close") && c.is_closed() && !c.can_go_on());
}
