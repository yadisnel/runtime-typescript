//! WebSocket, with the examples of RFC 6455 and RFC 7692.

use std::time::{Duration, Instant};

use rt_deflate::{Inflater, Status};
use rt_std_http::ws::handshake::{Agreed, Refused, Request, accept};
use rt_std_http::ws::{Conn, Event, SendError, Settings, Side, close};

fn mask() -> [u8; 4] {
    [0x37, 0xfa, 0x21, 0x3d]
}

fn conn(side: Side, compress: bool) -> Conn {
    Conn::new(Settings { side, compress: compress.then_some(15), max_message: 1000 })
}

fn server() -> Conn {
    conn(Side::Server, false)
}

fn client() -> Conn {
    conn(Side::Client(mask), false)
}

fn end(code: u16, reason: &str) -> Event {
    Event::Close { code, reason: reason.to_owned() }
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

/// A frame of a client with an empty mask.
fn frame(first: u8, data: &[u8]) -> Vec<u8> {
    let length = u8::try_from(data.len()).expect("a short frame");
    assert!(length < 126, "a short frame");
    [&[first, 0x80 | length, 0, 0, 0, 0], data].concat()
}

/// RFC 6455, section 5.7.
#[test]
fn the_examples_of_the_standard() {
    let mut one = client();
    one.send_text("Hello").expect("open");
    let masked = [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
    assert_eq!(one.take_output(), masked);
    assert_eq!(server().feed(&masked), [text("Hello")]);
    assert_eq!(client().feed(&[0x81, 0x05, b'H', b'e', b'l', b'l', b'o']), [text("Hello")]);
    let parts = [0x01, 0x03, b'H', b'e', b'l', 0x80, 0x02, b'l', b'o'];
    assert_eq!(client().feed(&parts), [text("Hello")]);

    let mut answering = server();
    let ping = [0x89, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
    assert_eq!(answering.feed(&ping), [Event::Ping(b"Hello".to_vec())]);
    assert_eq!(answering.take_output(), b"\x8a\x05Hello");
    assert_eq!(client().feed(b"\x8a\x05Hello"), [Event::Pong(b"Hello".to_vec())]);
}

/// RFC 7692, sections 7.2.3.1 to 7.2.3.5.
#[test]
fn the_examples_of_compressed_messages() {
    let messages: [&[u8]; 4] = [
        &[0xc1, 0x07, 0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00],
        &[0x41, 0x03, 0xf2, 0x48, 0xcd, 0x80, 0x04, 0xc9, 0xc9, 0x07, 0x00],
        &[0xc1, 0x0b, 0x00, 0x05, 0x00, 0xfa, 0xff, 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x00],
        &[0xc1, 0x08, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00],
    ];
    for message in messages {
        assert_eq!(conn(Side::Client(mask), true).feed(message), [text("Hello")], "{message:x?}");
        assert!(matches!(client().feed(message)[..], [Event::Close { code: 1002, .. }]), "nobody agreed to it");
    }
}

#[test]
fn messages_of_every_length_arrive_byte_by_byte() {
    for compress in [None, Some(8), Some(15)] {
        let settings = |side| Settings { side, compress, max_message: 1 << 20 };
        let (mut one, mut other) = (Conn::new(settings(Side::Client(mask))), Conn::new(settings(Side::Server)));
        for length in [0_u32, 1, 125, 126, 127, 65_535, 65_536, 70_000] {
            let data: Vec<u8> =
                (0..length).map(|at| u8::try_from((at % 7919 * 31 / 7) % 251).expect("a byte")).collect();
            one.send_binary(&data).expect("open");
            let sent = one.take_output();
            let got: Vec<Event> = sent.chunks(7).flat_map(|part| other.feed(part)).collect();
            assert!(got == [Event::Binary(data.clone())], "{length} bytes, compressed {compress:?}");
            other.send_binary(&data).expect("open");
            assert!(one.feed(&other.take_output()) == [Event::Binary(data)], "{length} bytes back");
        }
    }
    let mut one = conn(Side::Server, true);
    one.send_text(&"a".repeat(1000)).expect("open");
    assert!(one.waiting() < 100, "a message that repeats is short");
}

#[test]
fn control_frames_come_between_the_parts_of_a_message() {
    let bytes = [frame(0x01, b"a"), frame(0x89, b"p"), frame(0x00, b"b"), frame(0x80, b"c")].concat();
    assert_eq!(server().feed(&bytes), [Event::Ping(b"p".to_vec()), text("abc")]);
}

#[test]
fn each_side_ends_once_and_answers_the_end() {
    let (mut one, mut other) = (client(), server());
    one.close(Some(close::NORMAL), "bye").expect("a right end");
    one.close(None, "").expect("a second end does nothing");
    assert_eq!(one.send_text("late"), Err(SendError::Closed));
    assert_eq!(one.ping(b""), Err(SendError::Closed));
    other.send_text("on the way").expect("open");
    assert_eq!(other.feed(&one.take_output()), [end(1000, "bye")]);
    assert!(other.is_closed() && !one.is_closed());
    assert_eq!(one.feed(&other.take_output()), [text("on the way"), end(1000, "")]);
    assert!(one.is_closed() && one.take_output().is_empty());
    assert_eq!((one.feed(b"more"), one.finish()), (vec![], None));

    let mut silent = server();
    assert_eq!(silent.feed(&frame(0x88, b"")), [end(close::NONE, "")]);
    assert_eq!(silent.take_output(), [0x88, 0]);
    assert_eq!(server().finish(), Some(end(close::ABNORMAL, "")), "the socket ended alone");
}

#[test]
fn an_end_or_a_ping_that_no_frame_can_carry_is_not_sent() {
    let mut one = server();
    for code in [0, 999, 1004, 1005, 1006, 1015, 2999, 5000] {
        assert_eq!(one.close(Some(code), ""), Err(SendError::Code), "{code}");
        let wrong = frame(0x88, &code.to_be_bytes());
        assert!(matches!(server().feed(&wrong)[..], [Event::Close { code: 1002, .. }]), "{code}");
    }
    assert_eq!(one.close(None, "why"), Err(SendError::Code));
    assert_eq!(one.close(Some(3000), &"a".repeat(124)), Err(SendError::TooLong));
    assert_eq!(one.ping(&[0; 126]), Err(SendError::TooLong));
    one.ping(&[0; 125]).expect("open");
    one.close(Some(4999), &"a".repeat(123)).expect("a right end");
}

#[test]
fn a_frame_that_breaks_the_protocol_ends_the_connection() {
    let wrong: [(Vec<u8>, u16); 18] = [
        (vec![0x81, 0x01, b'a'], 1002),
        (frame(0xa1, b"a"), 1002),
        (frame(0x91, b"a"), 1002),
        (frame(0xc1, b"a"), 1002),
        (frame(0x83, b"a"), 1002),
        (frame(0x8b, b"a"), 1002),
        (frame(0x09, b"a"), 1002),
        (frame(0x80, b"a"), 1002),
        ([frame(0x01, b"a"), frame(0x81, b"b")].concat(), 1002),
        (vec![0x89, 0xfe, 0, 126, 0, 0, 0, 0], 1002),
        (vec![0x82, 0xfe, 0, 125, 0, 0, 0, 0], 1002),
        (vec![0x82, 0xff, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 0], 1002),
        (vec![0x82, 0xff, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 1002),
        (frame(0x88, b"a"), 1002),
        (frame(0x88, &[0x03, 0xe8, 0xff]), 1007),
        (frame(0x81, &[0xff]), 1007),
        (vec![0x82, 0xfe, 0x03, 0xe9, 0, 0, 0, 0], 1009),
        ([vec![0x02, 0xfe, 0x03, 0xe8, 0, 0, 0, 0], vec![0; 1000], frame(0x80, b"a")].concat(), 1009),
    ];
    for (bytes, expected) in wrong {
        let mut one = server();
        let events = one.feed(&bytes);
        assert!(matches!(events[..], [Event::Close { code, .. }] if code == expected), "{bytes:x?}: {events:?}");
        assert!(one.is_closed() && one.take_output()[2..4] == expected.to_be_bytes());
    }
}

#[test]
fn a_compressed_message_has_the_limit_of_what_it_says() {
    let mut one = Conn::new(Settings { side: Side::Client(mask), compress: Some(15), max_message: 1 << 20 });
    one.send_text(&"a".repeat(1001)).expect("open");
    let sent = one.take_output();
    assert!(matches!(conn(Side::Server, true).feed(&sent)[..], [Event::Close { code: 1009, .. }]));
    let broken = conn(Side::Server, true).feed(&frame(0xc1, &[0xff, 0xff]));
    assert!(matches!(broken[..], [Event::Close { code: 1007, .. }]));
}

/// Each block ends a stream, and what follows it is not read again.
#[test]
fn a_message_of_many_final_blocks_takes_no_time() {
    let blocks = [0x03, 0x00].repeat(1 << 19);
    let length = u64::try_from(blocks.len()).expect("a length").to_be_bytes();
    let message = [&[0xc2, 0xff][..], &length, &[0; 4], &blocks].concat();
    let mut one = Conn::new(Settings { side: Side::Server, compress: Some(15), max_message: 1 << 20 });
    let start = Instant::now();
    assert_eq!(one.feed(&message), [Event::Binary(Vec::new())]);
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
}

/// A reader that keeps its window, as the one of zlib, reads nothing after a final block (RFC 7692, section 7.2.3).
#[test]
fn no_compressed_message_ends_the_stream_of_its_reader() {
    let mut one = conn(Side::Server, true);
    let mut reader = Inflater::with_limit(1 << 20);
    let text = "a message ".repeat(50);
    for _ in 0..3 {
        one.send_text(&text).expect("open");
        let sent = one.take_output();
        assert_eq!((sent[0], usize::from(sent[1])), (0xc1, sent.len() - 2), "one frame, which is short");
        let mut got = Vec::new();
        let (_, status) = reader.feed(&[&sent[2..], &[0, 0, 0xff, 0xff]].concat(), &mut got).expect("a stream");
        assert_eq!((got, status == Status::Done), (text.as_bytes().to_vec(), false));
    }
}

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

const ASKED: [(&str, &str); 6] = [
    ("Host", "server.example.com"),
    ("Upgrade", "websocket"),
    ("Connection", "keep-alive, Upgrade"),
    ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ("Sec-WebSocket-Protocol", "chat, superchat"),
    ("Sec-WebSocket-Version", "13"),
];

fn names(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

/// RFC 6455, section 1.3.
#[test]
fn the_handshake_of_the_standard() {
    let (answer, agreed) = accept("GET", &fields(&ASKED), &names(&["other", "superchat"]), true).expect("a WebSocket");
    let expected = [
        ("Upgrade", "websocket"),
        ("Connection", "Upgrade"),
        ("Sec-WebSocket-Accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        ("Sec-WebSocket-Protocol", "superchat"),
    ];
    assert_eq!(answer, fields(&expected));
    assert_eq!(agreed, Agreed { protocol: Some("superchat".to_owned()), compress: None });
}

#[test]
fn a_request_that_is_not_of_a_websocket_is_refused() {
    let without = |name: &str| fields(&ASKED).into_iter().filter(|(field, _)| field != name).collect::<Vec<_>>();
    let refused = |fields: &[(String, String)]| accept("GET", fields, &[], true).expect_err("no WebSocket");
    assert_eq!(accept("POST", &fields(&ASKED), &[], true), Err(Refused::NotAnUpgrade));
    assert_eq!(refused(&without("Upgrade")), Refused::NotAnUpgrade);
    assert_eq!(refused(&without("Connection")), Refused::NotAnUpgrade);
    assert_eq!(refused(&without("Sec-WebSocket-Version")), Refused::Version);
    assert!(matches!(refused(&without("Sec-WebSocket-Key")), Refused::Request(_)));
    let twice = [fields(&ASKED), fields(&ASKED[3..4])].concat();
    assert!(matches!(refused(&twice), Refused::Request(_)));
    let short = [without("Sec-WebSocket-Key"), fields(&[("Sec-WebSocket-Key", "YQ==")])].concat();
    assert!(matches!(refused(&short), Refused::Request(_)));
}

#[test]
fn both_sides_agree_on_the_protocol_and_the_compression() {
    let request = Request::new([7; 16], names(&["a", "b"]), true);
    let (answer, agreed) = accept("GET", &request.fields(), &names(&["b"]), true).expect("a WebSocket");
    assert_eq!(agreed, Agreed { protocol: Some("b".to_owned()), compress: Some(15) });
    assert_eq!(request.check(101, &answer), Ok(agreed));
    let (plain, _) = accept("GET", &request.fields(), &[], false).expect("a WebSocket");
    assert_eq!(request.check(101, &plain), Ok(Agreed::default()));

    let with = |name: &str, value: &str| {
        let kept = plain.iter().filter(|(field, _)| field != name).cloned();
        kept.chain(fields(&[(name, value)])).collect::<Vec<_>>()
    };
    let wrong = [
        (200, plain.clone()),
        (101, with("Upgrade", "h2c")),
        (101, with("Connection", "close")),
        (101, with("Sec-WebSocket-Accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=")),
        (101, with("Sec-WebSocket-Protocol", "c")),
        (101, with("Sec-WebSocket-Extensions", "x-other")),
        (101, with("Sec-WebSocket-Extensions", "permessage-deflate")),
        (
            101,
            with("Sec-WebSocket-Extensions", "permessage-deflate; server_no_context_takeover; client_max_window_bits"),
        ),
        (
            101,
            with(
                "Sec-WebSocket-Extensions",
                "permessage-deflate; server_no_context_takeover; server_max_window_bits=7",
            ),
        ),
    ];
    for (status, fields) in wrong {
        assert!(matches!(request.check(status, &fields), Err(Refused::Answer(_))), "{status} {fields:?}");
    }
    let window = |rest: &str| {
        let answer = format!("permessage-deflate; server_no_context_takeover{rest}");
        request.check(101, &with("Sec-WebSocket-Extensions", &answer)).expect("a WebSocket").compress
    };
    assert_eq!(window(""), Some(15));
    assert_eq!(window("; client_max_window_bits=9"), Some(9));
    assert_eq!(window("; server_max_window_bits=9"), Some(15), "it is the one of the messages of the server");
}

/// RFC 7692, section 7.1.
#[test]
fn a_compression_that_the_server_cannot_do_is_passed_over() {
    let compresses = |offer: &str| {
        let asked = [fields(&ASKED), fields(&[("Sec-WebSocket-Extensions", offer)])].concat();
        let (answer, agreed) = accept("GET", &asked, &[], true).expect("a WebSocket");
        let window = agreed.compress?;
        let extension = answer.iter().find(|(name, _)| name == "Sec-WebSocket-Extensions").expect("its extension");
        assert_eq!(extension.1.contains("server_max_window_bits"), offer.contains("server_max_window_bits"), "{offer}");
        assert!(
            !extension.1.contains("server_max") || extension.1.ends_with(&format!("server_max_window_bits={window}"))
        );
        Some(window)
    };
    for (offer, window) in [
        ("permessage-deflate", 15),
        ("permessage-deflate; client_max_window_bits", 15),
        ("x, permessage-deflate; client_max_window_bits=10; server_max_window_bits=15", 15),
        ("permessage-deflate; server_max_window_bits=\"10\", permessage-deflate", 10),
        ("permessage-deflate; server_max_window_bits=8", 8),
    ] {
        assert_eq!(compresses(offer), Some(window), "{offer}");
    }
    for offer in [
        "permessage-deflate; server_max_window_bits",
        "permessage-deflate; server_max_window_bits=7",
        "permessage-deflate; server_max_window_bits=09",
        "permessage-deflate; client_max_window_bits=16",
        "permessage-deflate; other",
        "permessage-deflate; client_no_context_takeover; client_no_context_takeover",
        "permessage-deflate; server_no_context_takeover=1",
    ] {
        assert_eq!(compresses(offer), None, "{offer}");
    }
}
