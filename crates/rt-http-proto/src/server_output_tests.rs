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
/// The largest window (RFC 9113, section 6.9.1).
const WIDEST: u32 = (1 << 31) - 1;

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
    c.take_output();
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
        c.respond(id, &whole(body(id)));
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
        assert!(c.out.len() < limits::MAX_OUTPUT + limits::MAX_PIPELINED * (BODY + 100));
        let more = c.take_output();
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
    assert!(c.take_output().ends_with(&body_of(REQUESTS + 1)));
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
            output.extend(c.take_output());
        }
        assert!(c.wants_read());
        let found = c.feed(&get(stream), 0);
        assert_eq!(answer(&mut c, found, body_of), 1);
    }
    assert!(late > 10, "{late}");
    output.extend(c.take_output());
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
    assert!(data_of(&c.take_output()).0.is_empty());
    // The client is heard, and asks for something else before it opens the windows.
    assert!(c.wants_read());
    c.feed(&frame(kind::PING, 0, 0, &[7; 8]), 0);
    assert_eq!(c.take_output(), frame(kind::PING, flag::ACK, 0, &[7; 8]));
    let found = c.feed(&get(5), 0);
    assert_eq!(answer(&mut c, found, |_| b"small".to_vec()), 1);
    let mut output = Vec::new();
    for stream in [5, 0, 3, 1] {
        assert!(c.wants_read());
        c.feed(&update(stream, REST), 0);
        output.extend(c.take_output());
    }
    let (data, mut ended) = data_of(&output);
    ended.sort_unstable();
    assert_eq!(ended, [1, 3, 5]);
    assert!(data[&1] == large(1) && data[&3] == large(3) && data[&5] == b"small");
}
