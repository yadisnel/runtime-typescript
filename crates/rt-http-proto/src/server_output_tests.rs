//! Clients that ask for much and read late: what they may leave in memory, and that they lose nothing.

#![cfg_attr(coverage, coverage(off))]

use std::collections::BTreeMap;

use super::*;
use crate::hpack::{Encoder, Field};
use crate::http2::{FRAME_HEADER, PREFACE, flag, kind, setting};

const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: h\r\n\r\n";
/// More than run at once in a connection.
const REQUESTS: u32 = 250;
/// A few of them fill the output.
const BODY: usize = 60_000;
/// What a connection of HTTP/1.1 keeps at most of those answers.
const MOST: usize = (1 << 20) + 16 * (BODY + 100);
/// The largest window (RFC 9113, section 6.9.1).
const WIDEST: u32 = (1 << 31) - 1;

/// All that waits for the client.
fn taken(c: &mut Conn) -> Vec<u8> {
    std::iter::from_fn(|| Some(c.take_output()).filter(|piece| !piece.is_empty()))
        .flatten()
        .collect()
}

/// The answer to the request `n`, which no other one has.
fn body_of(n: u32) -> Vec<u8> {
    n.to_be_bytes().repeat(BODY / 4)
}

fn whole(body: Vec<u8>) -> Response {
    Response { status: 200, headers: Vec::new(), body }
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("a test frame is small").to_be_bytes();
    [&length[1..], &[kind, flags], &stream.to_be_bytes(), payload].concat()
}

/// A connection of HTTP/2 whose client gives each stream a window of `window` bytes.
fn http2(window: u32) -> Conn {
    let mut c = Conn::new(Some(Protocol::Http2), Settings::default(), 0);
    let first = [&setting::INITIAL_WINDOW_SIZE.to_be_bytes()[..], &window.to_be_bytes()].concat();
    c.feed(&[PREFACE, &frame(kind::SETTINGS, 0, 0, &first)].concat(), 0);
    taken(&mut c);
    c
}

/// More window for `stream`, or for the connection when it is 0.
fn update(stream: u32, more: u32) -> Vec<u8> {
    frame(kind::WINDOW_UPDATE, 0, stream, &more.to_be_bytes())
}

/// What is left to the window that a connection begins with.
const REST: u32 = WIDEST - 65_535;

fn get(stream: u32) -> Vec<u8> {
    let fields = [(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "h")];
    let block = Encoder::new().encode(&fields.map(|(name, value)| Field::new(name, value)));
    frame(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, stream, &block)
}

/// The data of each stream in `bytes`, and the streams in the order of their ends.
fn data_of(mut bytes: &[u8]) -> (BTreeMap<u32, Vec<u8>>, Vec<u32>) {
    let (mut data, mut ended) = (BTreeMap::<u32, Vec<u8>>::new(), Vec::new());
    while let [a, b, c, kind, flags, s0, s1, s2, s3, ..] = *bytes {
        let end = FRAME_HEADER + u32::from_be_bytes([0, a, b, c]) as usize;
        let stream = u32::from_be_bytes([s0, s1, s2, s3]);
        if kind == kind::DATA {
            data.entry(stream).or_default().extend_from_slice(&bytes[FRAME_HEADER..end]);
            if flags & flag::END_STREAM != 0 {
                ended.push(stream);
            }
        }
        bytes = &bytes[end..];
    }
    (data, ended)
}

/// Answers all the requests of `found`, and says how many they were.
fn answer(c: &mut Conn, found: Vec<Incoming>, body: impl Fn(u32) -> Vec<u8>) -> usize {
    let count = found.len();
    for incoming in found {
        let Incoming::Request { id, .. } = incoming else { panic!("{incoming:?}") };
        c.respond(id, whole(body(id)));
    }
    count
}

#[test]
fn late_output_of_http1_is_whole_and_in_order() {
    let mut c = Conn::new(Some(Protocol::Http1), Settings::default(), 0);
    let mut found = c.feed(&GET.repeat(REQUESTS as usize), 0);
    let mut output = Vec::new();
    loop {
        // The client reads nothing until no more answers come.
        while answer(&mut c, found, body_of) > 0 {
            found = c.feed(&[], 0);
        }
        assert!(c.out.len() < MOST);
        let more = taken(&mut c);
        if more.is_empty() {
            break;
        }
        output.extend(more);
        found = c.feed(&[], 0);
    }
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {BODY}\r\n\r\n");
    let expected = (1..=REQUESTS).flat_map(|n| [head.clone().into_bytes(), body_of(n)].concat());
    assert!(expected.eq(output));
    // The connection goes on.
    let found = c.feed(GET, 0);
    assert_eq!(answer(&mut c, found, body_of), 1);
    assert!(taken(&mut c).ends_with(&body_of(REQUESTS + 1)));
}

#[test]
fn a_large_body_waits_without_a_copy() {
    let mut c = Conn::new(Some(Protocol::Http1), Settings::default(), 0);
    let found = c.feed(&GET.repeat(3), 0);
    let mut places = Vec::new();
    answer(&mut c, found.into_iter().rev().collect(), |_| vec![b'x'; limits::MAX_OUTPUT]);
    while !c.out.is_empty() {
        let piece = c.take_output();
        assert!(piece.len() <= limits::MAX_OUTPUT);
        places.push(piece.len());
    }
    // Each body goes as it came, and its head before it.
    assert_eq!(places.iter().filter(|length| **length == limits::MAX_OUTPUT).count(), 3);
    assert_eq!(places.len(), 6);
    let found = c.feed(GET, 0);
    let [Incoming::Request { id, .. }] = found[..] else { panic!("{found:?}") };
    let body = vec![b'x'; limits::MAX_OUTPUT];
    let place = body.as_ptr();
    c.respond(id, whole(body));
    c.take_output();
    let sent = c.take_output();
    assert_eq!(sent.as_ptr(), place);
}

#[test]
fn answers_that_wait_for_the_first_one_count_as_output() {
    const PART: usize = limits::MAX_OUTPUT / 4;
    let mut c = Conn::new(Some(Protocol::Http1), Settings::default(), 0);
    let mut found = c.feed(&GET.repeat(5), 0);
    let first = found.remove(0);
    let last = found.split_off(3);
    answer(&mut c, found, |_| vec![b'x'; PART]);
    assert!(c.wants_read(), "three parts of four wait");
    answer(&mut c, last, |_| vec![b'x'; PART]);
    // Nothing goes out before the first answer, and no other request begins.
    assert!(c.take_output().is_empty() && !c.wants_read());
    assert_eq!(c.feed(GET, 1), []);
    answer(&mut c, vec![first], |_| b"first".to_vec());
    assert_eq!(c.feed(&[], 2), []);
    let output = taken(&mut c);
    assert_eq!(output.windows(8).filter(|word| word == b"HTTP/1.1").count(), 5);
    assert!(c.wants_read());
    assert_eq!(c.feed(&[], 3).len(), 1);
}

#[test]
fn late_output_of_http2_is_whole_and_in_order() {
    let mut c = http2(WIDEST);
    c.feed(&update(0, REST), 0);
    let streams: Vec<u32> = (0..REQUESTS).map(|n| 2 * n + 1).collect();
    let (mut output, mut late) = (Vec::new(), 0);
    for &stream in &streams {
        if !c.wants_read() {
            late += 1;
            output.extend(taken(&mut c));
        }
        assert!(c.wants_read());
        let found = c.feed(&get(stream), 0);
        assert_eq!(answer(&mut c, found, body_of), 1);
    }
    assert!(late > 10, "{late}");
    output.extend(taken(&mut c));
    let (data, ended) = data_of(&output);
    assert_eq!(ended, streams);
    assert!(streams.iter().all(|stream| data[stream] == body_of(*stream)));
    let found = c.feed(&get(2 * REQUESTS + 1), 0);
    assert_eq!(answer(&mut c, found, body_of), 1);
}

#[test]
fn output_that_waits_for_a_window_does_not_stop_the_reads() {
    const LARGE: usize = 3 * limits::MAX_OUTPUT;
    let large = |stream: u32| stream.to_be_bytes().repeat(LARGE / 4);
    let mut c = http2(0);
    for stream in [1, 3] {
        let found = c.feed(&get(stream), 0);
        assert_eq!(answer(&mut c, found, large), 1);
    }
    assert!(data_of(&taken(&mut c)).0.is_empty());
    // The client is heard, and asks for something else before it opens the windows.
    assert!(c.wants_read());
    c.feed(&frame(kind::PING, 0, 0, &[7; 8]), 0);
    assert_eq!(taken(&mut c), frame(kind::PING, flag::ACK, 0, &[7; 8]));
    let found = c.feed(&get(5), 0);
    assert_eq!(answer(&mut c, found, |_| b"small".to_vec()), 1);
    let mut output = Vec::new();
    for stream in [5, 0, 3, 1] {
        assert!(c.wants_read());
        c.feed(&update(stream, REST), 0);
        output.extend(taken(&mut c));
    }
    let (data, mut ended) = data_of(&output);
    ended.sort_unstable();
    assert_eq!(ended, [1, 3, 5]);
    assert!(data[&1] == large(1) && data[&3] == large(3) && data[&5] == b"small");
}

/// The time of each update of the windows in the tests of a client that opens them little by little.
const STEP_MS: u64 = limits::IDLE_TIMEOUT_MS - 1_000;

#[test]
fn output_does_not_wait_for_a_window_that_opens_byte_by_byte() {
    let mut c = http2(0);
    let found = c.feed(&get(1), 0);
    assert_eq!(answer(&mut c, found, body_of), 1);
    let mut cancelled = Vec::new();
    for step in 1..=10 {
        let now = step * STEP_MS;
        cancelled.extend(c.expire(now));
        c.feed(&update(1, 1), now);
    }
    assert_eq!(cancelled, [Incoming::Cancelled { id: 1 }]);
}

#[test]
fn output_of_a_slow_client_that_reads_is_not_cut() {
    let mut c = http2(0);
    let found = c.feed(&get(1), 0);
    assert_eq!(answer(&mut c, found, body_of), 1);
    let mut output = Vec::new();
    for step in 1..=6 {
        let now = step * STEP_MS;
        assert_eq!(c.expire(now), []);
        c.feed(&update(1, 10_000), now);
        output.extend(taken(&mut c));
    }
    assert_eq!(data_of(&output).0[&1], body_of(1));
}

#[test]
fn output_does_not_wait_for_a_connection_that_opens_byte_by_byte() {
    let mut c = http2(WIDEST);
    for stream in [1, 3, 5] {
        let found = c.feed(&get(stream), 0);
        assert_eq!(answer(&mut c, found, body_of), 1);
    }
    let mut cancelled = Vec::new();
    for step in 1..=10 {
        let now = step * STEP_MS;
        cancelled.extend(c.expire(now));
        c.feed(&update(0, 1), now);
    }
    // The first one fits in the window that a connection begins with.
    assert_eq!(cancelled, [3, 5].map(|id| Incoming::Cancelled { id }));
    // Nothing waits, so there is no time for it.
    assert_eq!(c.deadline_ms(), 10 * STEP_MS + limits::IDLE_TIMEOUT_MS);
}

#[test]
fn output_that_waits_for_that_of_other_streams_is_not_cut() {
    let mut c = http2(WIDEST);
    for stream in [1, 3, 5] {
        let found = c.feed(&get(stream), 0);
        assert_eq!(answer(&mut c, found, body_of), 1);
    }
    let mut output = taken(&mut c);
    for step in 1..=12 {
        let now = step * STEP_MS;
        assert_eq!(c.expire(now), [], "{step}");
        c.feed(&update(0, 10_000), now);
        output.extend(taken(&mut c));
    }
    let (data, ended) = data_of(&output);
    assert_eq!(ended, [1, 3, 5]);
    assert!(ended.iter().all(|stream| data[stream] == body_of(*stream)));
}

#[test]
fn output_that_ends_or_that_has_all_gone_has_no_least() {
    let mut c = http2(0);
    let found = c.feed(&get(1), 0);
    assert_eq!(answer(&mut c, found, |_| vec![1; 500]), 1);
    assert_eq!(c.expire(STEP_MS), []);
    c.feed(&update(1, 500), STEP_MS);
    assert_eq!(data_of(&taken(&mut c)).1, [1]);
    // A body in chunks that has nothing to send waits for its program, whatever its client has taken.
    let found = c.feed(&[get(3), update(3, 100)].concat(), STEP_MS);
    assert_eq!(found.len(), 1);
    c.start_stream(3, 200, &[]);
    c.stream(3, b"event");
    assert_eq!(data_of(&taken(&mut c)).0[&3], b"event");
    for step in 2..=10 {
        c.touch(step * STEP_MS);
        assert_eq!(c.expire(step * STEP_MS), []);
    }
    c.stream(3, b"event");
    assert_eq!(data_of(&taken(&mut c)).0[&3], b"event");
}
