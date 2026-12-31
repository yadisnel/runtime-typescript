#![cfg_attr(coverage, coverage(off))]

use super::*;

/// A frame the server wrote.
#[derive(Debug, PartialEq)]
struct Out {
    kind: u8,
    flags: u8,
    stream: u32,
    payload: Vec<u8>,
}

fn frames(mut bytes: &[u8]) -> Vec<Out> {
    let mut out = Vec::new();
    while bytes.len() >= FRAME_HEADER {
        let len =
            (usize::from(bytes[0]) << 16) | (usize::from(bytes[1]) << 8) | usize::from(bytes[2]);
        out.push(Out {
            kind: bytes[3],
            flags: bytes[4],
            stream: u32_at(&bytes[5..9]),
            payload: bytes[FRAME_HEADER..FRAME_HEADER + len].to_vec(),
        });
        bytes = &bytes[FRAME_HEADER + len..];
    }
    assert!(bytes.is_empty(), "a cut frame");
    out
}

fn raw(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    frame(&mut out, kind, flags, stream, payload);
    out
}

/// A client that has sent its preface and SETTINGS, and whose server answered.
struct Client {
    conn: Connection,
    enc: hpack::Encoder,
    dec: hpack::Decoder,
}

impl Client {
    fn new() -> Client {
        Client::with(Settings::default(), &[])
    }

    fn with(settings: Settings, client_settings: &[(u16, u32)]) -> Client {
        let mut conn = Connection::new(settings);
        let first = frames(&conn.take_output());
        assert_eq!(first[0].kind, kind::SETTINGS);
        let mut p = Vec::new();
        for (id, v) in client_settings {
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(&v.to_be_bytes());
        }
        let mut hello = PREFACE.to_vec();
        hello.extend(raw(kind::SETTINGS, 0, 0, &p));
        assert_eq!(conn.feed(&hello), []);
        let acked = frames(&conn.take_output());
        assert_eq!(
            acked,
            [Out { kind: kind::SETTINGS, flags: flag::ACK, stream: 0, payload: vec![] }]
        );
        Client { conn, enc: hpack::Encoder::new(), dec: hpack::Decoder::new(4096, 1 << 20) }
    }

    fn block(&mut self, fields: &[(&str, &str)]) -> Vec<u8> {
        let fields: Vec<Field> = fields.iter().map(|(n, v)| Field::new(*n, *v)).collect();
        self.enc.encode(&fields)
    }

    fn headers(&mut self, stream: u32, fields: &[(&str, &str)], end: bool) -> Vec<Event> {
        let block = self.block(fields);
        let flags = flag::END_HEADERS | if end { flag::END_STREAM } else { 0 };
        self.conn.feed(&raw(kind::HEADERS, flags, stream, &block))
    }

    fn get(&mut self, stream: u32, path: &str) -> Vec<Event> {
        self.headers(
            stream,
            &[
                (":method", "GET"),
                (":scheme", "https"),
                (":path", path),
                (":authority", "db.example"),
            ],
            true,
        )
    }

    fn out(&mut self) -> Vec<Out> {
        frames(&self.conn.take_output())
    }

    /// The fields of a HEADERS payload the server wrote.
    fn fields(&mut self, payload: &[u8]) -> Vec<(String, String)> {
        self.dec
            .decode(payload)
            .expect("block")
            .into_iter()
            .map(|f| {
                (
                    String::from_utf8(f.name).expect("from_utf8 succeeds"),
                    String::from_utf8(f.value).expect("from_utf8 succeeds"),
                )
            })
            .collect()
    }
}

fn request(events: &[Event]) -> (u32, Request) {
    match events {
        [Event::Request { stream, request }] => (*stream, request.clone()),
        other => panic!("{other:?}"),
    }
}

fn failed(events: &[Event]) -> u32 {
    match events.last() {
        Some(Event::Failed { code }) => *code,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_server_announces_its_settings_first() {
    let mut conn = Connection::new(Settings::default());
    let out = frames(&conn.take_output());
    assert_eq!(out[0].kind, kind::SETTINGS);
    assert_eq!(out[0].payload.len(), 42);
    // The connection window grows to the stream window: 1 MiB less the default 65 535.
    assert_eq!(out[1].kind, kind::WINDOW_UPDATE);
    assert_eq!(u32_at(&out[1].payload), (1 << 20) - DEFAULT_WINDOW);
    let small = Settings { initial_window: DEFAULT_WINDOW, ..Settings::default() };
    assert_eq!(frames(&Connection::new(small).take_output()).len(), 1);
    assert_eq!(server_alpn(), [b"h2".to_vec(), b"http/1.1".to_vec()]);
}

#[test]
fn a_get_arrives_whole_and_its_answer_goes_back() {
    let mut c = Client::new();
    let (stream, req) = request(&c.get(1, "/v1/databases"));
    assert_eq!(stream, 1);
    assert_eq!(req.method, "GET");
    assert_eq!(req.target, "/v1/databases");
    assert_eq!(req.headers, [("host".to_owned(), "db.example".to_owned())]);
    c.conn
        .respond(
            1,
            200,
            &[
                ("Content-Type".into(), "application/json".into()),
                ("Connection".into(), "close".into()),
            ],
            b"[]",
        )
        .expect("respond succeeds");
    let out = c.out();
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!((out[0].kind, out[0].flags), (kind::HEADERS, flag::END_HEADERS));
    let fields = c.fields(&out[0].payload.clone());
    assert_eq!(
        fields,
        [
            (":status".to_owned(), "200".to_owned()),
            ("content-type".to_owned(), "application/json".to_owned()),
            ("content-length".to_owned(), "2".to_owned()),
        ]
    );
    assert_eq!(
        (out[1].kind, out[1].flags, out[1].payload.as_slice()),
        (kind::DATA, flag::END_STREAM, &b"[]"[..])
    );
    // The stream is gone: nothing more may be sent on it.
    assert_eq!(c.conn.send_data(1, b"x", true), Err(SendError::Closed));
    assert_eq!(c.conn.respond(1, 200, &[], b""), Err(SendError::Closed));
}

#[test]
fn a_post_body_comes_in_data_frames_with_padding_and_trailers() {
    let mut c = Client::new();
    assert_eq!(
        c.headers(
            3,
            &[(":method", "POST"), (":scheme", "https"), (":path", "/x"), ("content-length", "5")],
            false
        ),
        []
    );
    // A padded frame: one byte of pad length, the data, three bytes of padding.
    let mut padded = vec![3];
    padded.extend_from_slice(b"hel");
    padded.extend_from_slice(&[0, 0, 0]);
    assert_eq!(c.conn.feed(&raw(kind::DATA, flag::PADDED, 3, &padded)), []);
    let updates = c.out();
    assert_eq!(updates.len(), 2, "{updates:?}");
    assert!(updates.iter().all(|f| f.kind == kind::WINDOW_UPDATE && u32_at(&f.payload) == 7));
    assert_eq!(c.conn.feed(&raw(kind::DATA, 0, 3, b"lo")), []);
    let block = c.block(&[("x-checksum", "1")]);
    let (_, req) =
        request(&c.conn.feed(&raw(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 3, &block)));
    assert_eq!(req.body, b"hello");
    assert!(!req.headers.iter().any(|(n, _)| n == "host"));
}

#[test]
fn a_header_block_may_go_on_in_continuation_frames() {
    let mut c = Client::new();
    let block = c.block(&[
        (":method", "GET"),
        (":scheme", "https"),
        (":path", "/a"),
        ("x-long", &"v".repeat(300)),
    ]);
    let (a, b) = block.split_at(10);
    assert_eq!(c.conn.feed(&raw(kind::HEADERS, flag::END_STREAM, 1, a)), []);
    let (_, req) = request(&c.conn.feed(&raw(kind::CONTINUATION, flag::END_HEADERS, 1, b)));
    assert_eq!(req.headers[0].1.len(), 300);
    // Anything else in the middle of a block is a connection error.
    let mut c = Client::new();
    let block = c.block(&[(":method", "GET"), (":scheme", "https"), (":path", "/a")]);
    c.conn.feed(&raw(kind::HEADERS, flag::END_STREAM, 1, &block));
    assert_eq!(failed(&c.conn.feed(&raw(kind::PING, 0, 0, &[0; 8]))), code::PROTOCOL_ERROR);
    let goaway = c.out();
    assert_eq!(goaway[0].kind, kind::GOAWAY);
    assert_eq!(u32_at(&goaway[0].payload[4..]), code::PROTOCOL_ERROR);
    assert!(c.conn.is_closed());
    assert_eq!(c.conn.feed(b"more"), []);
    // A CONTINUATION nobody expects.
    let mut c = Client::new();
    assert_eq!(
        failed(&c.conn.feed(&raw(kind::CONTINUATION, flag::END_HEADERS, 1, &[0x82]))),
        code::PROTOCOL_ERROR
    );
}

#[test]
fn malformed_requests_reset_their_stream() {
    let cases: [&[(&str, &str)]; 9] = [
        &[(":method", "GET"), (":path", "/")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("Upper", "x")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("connection", "keep-alive")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("te", "gzip")],
        &[(":method", "GET"), ("x", "1"), (":scheme", "https"), (":path", "/")],
        &[(":method", "GET"), (":method", "GET"), (":scheme", "https"), (":path", "/")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), (":status", "200")],
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("content-length", "x")],
    ];
    for fields in cases {
        let mut c = Client::new();
        assert_eq!(c.headers(1, fields, true), [], "{fields:?}");
        let out = c.out();
        assert_eq!(out.len(), 1, "{fields:?}: {out:?}");
        assert_eq!(
            (out[0].kind, out[0].stream, u32_at(&out[0].payload)),
            (kind::RST_STREAM, 1, code::PROTOCOL_ERROR)
        );
    }
    // A body whose length is not the announced one.
    let mut c = Client::new();
    c.headers(
        1,
        &[(":method", "POST"), (":scheme", "https"), (":path", "/"), ("content-length", "4")],
        false,
    );
    assert_eq!(c.conn.feed(&raw(kind::DATA, flag::END_STREAM, 1, b"abc")), []);
    let out = c.out();
    assert_eq!(
        out.last().map(|f| (f.kind, u32_at(&f.payload))),
        Some((kind::RST_STREAM, code::PROTOCOL_ERROR))
    );
    // `te: trailers` is the one `te` allowed.
    let mut c = Client::new();
    let events = c.headers(
        1,
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("te", "trailers")],
        true,
    );
    assert_eq!(request(&events).0, 1);
}

#[test]
fn bodies_and_fields_past_their_limits_are_refused_with_their_status() {
    let settings = Settings { max_body: 4, max_header_list: 200, ..Settings::default() };
    let mut c = Client::with(settings, &[]);
    c.out();
    let ev = c.headers(
        1,
        &[(":method", "POST"), (":scheme", "https"), (":path", "/"), ("content-length", "5")],
        false,
    );
    assert_eq!(ev, [Event::Refused { stream: 1, status: 413 }]);
    let ev = c.headers(3, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    assert_eq!(ev, []);
    assert_eq!(
        c.conn.feed(&raw(kind::DATA, 0, 3, b"abcde")),
        [Event::Refused { stream: 3, status: 413 }]
    );
    // What follows is dropped.
    assert_eq!(c.conn.feed(&raw(kind::DATA, flag::END_STREAM, 3, b"f")), []);
    c.conn.respond(3, 413, &[], b"").expect("respond succeeds");
    let ev = c.headers(
        5,
        &[(":method", "GET"), (":scheme", "https"), (":path", "/"), ("x-big", &"b".repeat(200))],
        true,
    );
    assert_eq!(ev, [Event::Refused { stream: 5, status: 431 }]);
    c.out();
    // Answered before the client ended its side: the stream is reset with NO_ERROR.
    c.conn.respond(1, 413, &[], b"").expect("respond succeeds");
    let out = c.out();
    assert_eq!(
        out.last().map(|f| (f.kind, u32_at(&f.payload))),
        Some((kind::RST_STREAM, code::NO_ERROR))
    );
}

#[test]
fn answers_wait_for_the_flow_control_windows() {
    let mut c = Client::with(
        Settings::default(),
        &[(setting::INITIAL_WINDOW_SIZE, 10), (setting::MAX_FRAME_SIZE, 16_384)],
    );
    request(&c.get(1, "/"));
    c.conn.respond(1, 200, &[], &[7u8; 25]).expect("respond succeeds");
    let out = c.out();
    assert_eq!(
        out.iter().filter(|f| f.kind == kind::DATA).map(|f| f.payload.len()).sum::<usize>(),
        10
    );
    assert_eq!(c.conn.pending(1), 15);
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &12u32.to_be_bytes()));
    let out = c.out();
    assert_eq!(out.len(), 1);
    assert_eq!((out[0].payload.len(), out[0].flags), (12, 0));
    // A larger initial window opens every stream.
    c.conn.feed(&raw(kind::SETTINGS, 0, 0, &[0, 4, 0, 0, 0, 100]));
    let out = c.out();
    assert_eq!(out[1].payload.len(), 3);
    assert_eq!(out[1].flags, flag::END_STREAM);
    assert_eq!(c.conn.pending(1), 0);
    // The connection window counts too: 65 535 for all streams.
    let mut c = Client::with(Settings::default(), &[(setting::INITIAL_WINDOW_SIZE, 1 << 20)]);
    request(&c.get(1, "/"));
    c.conn.respond(1, 200, &[], &vec![1u8; 70_000]).expect("respond succeeds");
    let data: usize =
        c.out().iter().filter(|f| f.kind == kind::DATA).map(|f| f.payload.len()).sum();
    assert_eq!(data, 65_535);
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 0, &10_000u32.to_be_bytes()));
    let last = c.out();
    assert_eq!(last.iter().map(|f| f.payload.len()).sum::<usize>(), 70_000 - 65_535);
    assert_eq!(last.last().map(|f| f.flags), Some(flag::END_STREAM));
}

#[test]
fn streamed_answers_send_headers_then_data() {
    let mut c = Client::new();
    request(&c.get(1, "/events"));
    c.conn
        .send_headers(1, 200, &[("content-type".into(), "text/event-stream".into())], false)
        .expect("send_headers succeeds");
    c.conn.send_data(1, b"data: 1\n\n", false).expect("send_data succeeds");
    c.conn.send_data(1, b"", true).expect("send_data succeeds");
    let out = c.out();
    let kinds: Vec<(u8, u8)> = out.iter().map(|f| (f.kind, f.flags)).collect();
    assert_eq!(
        kinds,
        [(kind::HEADERS, flag::END_HEADERS), (kind::DATA, 0), (kind::DATA, flag::END_STREAM)]
    );
    // A long block of fields goes in CONTINUATION frames of the peer's frame size.
    request(&c.get(3, "/"));
    let big: Vec<(String, String)> =
        (0..40).map(|i| (format!("x-{i}"), "v".repeat(1000))).collect();
    c.conn.send_headers(3, 200, &big, true).expect("send_headers succeeds");
    let out = c.out();
    assert_eq!((out[0].kind, out[0].flags), (kind::HEADERS, flag::END_STREAM));
    assert!(out[1..].iter().all(|f| f.kind == kind::CONTINUATION));
    assert_eq!(out.last().map(|f| f.flags), Some(flag::END_HEADERS));
    assert_eq!(c.conn.send_headers(9, 200, &[], true), Err(SendError::Closed));
}

#[test]
fn ping_settings_goaway_and_reset() {
    let mut c = Client::new();
    c.conn.feed(&raw(kind::PING, 0, 0, b"12345678"));
    assert_eq!(
        c.out(),
        [Out { kind: kind::PING, flags: flag::ACK, stream: 0, payload: b"12345678".to_vec() }]
    );
    assert_eq!(c.conn.feed(&raw(kind::PING, flag::ACK, 0, b"12345678")), []);
    assert_eq!(c.conn.feed(&raw(kind::SETTINGS, flag::ACK, 0, &[])), []);
    assert_eq!(c.conn.feed(&raw(0x42, 0, 0, b"unknown")), []);
    assert_eq!(c.conn.feed(&raw(kind::PRIORITY, 0, 1, &[0, 0, 0, 0, 7])), []);
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    assert_eq!(
        c.conn.feed(&raw(kind::RST_STREAM, 0, 1, &code::CANCEL.to_be_bytes())),
        [Event::Reset { stream: 1, code: code::CANCEL }]
    );
    // Data on the reset stream: STREAM_CLOSED.
    c.out();
    c.conn.feed(&raw(kind::DATA, 0, 1, b"x"));
    let out = c.out();
    assert_eq!(
        out.last().map(|f| (f.kind, u32_at(&f.payload))),
        Some((kind::RST_STREAM, code::STREAM_CLOSED))
    );
    let mut away = 1u32.to_be_bytes().to_vec();
    away.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(c.conn.feed(&raw(kind::GOAWAY, 0, 0, &away)), [Event::GoAway { code: 0 }]);
    assert!(c.conn.is_closed());
    // The client may still ask (RFC 9113, section 6.8), and its answer goes before the end.
    assert_eq!(request(&c.get(5, "/")).0, 5);
    assert!(!c.conn.is_closed());
    // After a GOAWAY of the server new streams are ignored, and the last one it names does not change.
    let mut s = Client::new();
    request(&s.get(1, "/"));
    s.conn.go_away();
    assert_eq!(s.get(3, "/"), []);
    s.conn.feed(&raw(kind::PING, 0, 1, &[0; 8]));
    let last: Vec<u32> = s.out().iter().map(|f| u32_at(&f.payload)).collect();
    assert_eq!(last, [1, 1]);
}

#[test]
fn too_many_streams_are_refused() {
    let mut c = Client::with(Settings { max_concurrent_streams: 1, ..Settings::default() }, &[]);
    c.out();
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    c.headers(3, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    let out = c.out();
    assert_eq!(out.last().map(|f| (f.stream, u32_at(&f.payload))), Some((3, code::REFUSED_STREAM)));
    // The refused block was still decoded: the next one reads with the same table.
    assert_eq!(c.conn.feed(&raw(kind::RST_STREAM, 0, 1, &0u32.to_be_bytes())).len(), 1);
    assert_eq!(request(&c.get(5, "/")).0, 5);
}

#[test]
fn protocol_violations_end_the_connection() {
    let bad: Vec<(Vec<u8>, u32)> = vec![
        (raw(kind::HEADERS, flag::END_HEADERS, 2, &[0x82]), code::PROTOCOL_ERROR),
        (raw(kind::DATA, 0, 0, b""), code::PROTOCOL_ERROR),
        (raw(kind::DATA, 0, 9, b"x"), code::PROTOCOL_ERROR),
        (raw(kind::PRIORITY, 0, 0, &[0; 5]), code::PROTOCOL_ERROR),
        (raw(kind::RST_STREAM, 0, 1, &[0; 3]), code::FRAME_SIZE_ERROR),
        (raw(kind::RST_STREAM, 0, 7, &[0; 4]), code::PROTOCOL_ERROR),
        (raw(kind::SETTINGS, 0, 1, &[]), code::PROTOCOL_ERROR),
        (raw(kind::SETTINGS, flag::ACK, 0, &[0; 6]), code::FRAME_SIZE_ERROR),
        (raw(kind::SETTINGS, 0, 0, &[0; 5]), code::FRAME_SIZE_ERROR),
        (raw(kind::SETTINGS, 0, 0, &[0, 2, 0, 0, 0, 2]), code::PROTOCOL_ERROR),
        (raw(kind::SETTINGS, 0, 0, &[0, 4, 0x80, 0, 0, 0]), code::FLOW_CONTROL_ERROR),
        (raw(kind::SETTINGS, 0, 0, &[0, 5, 0, 0, 0, 1]), code::PROTOCOL_ERROR),
        (raw(kind::PUSH_PROMISE, flag::END_HEADERS, 1, &[0, 0, 0, 2]), code::PROTOCOL_ERROR),
        (raw(kind::PING, 0, 1, &[0; 8]), code::PROTOCOL_ERROR),
        (raw(kind::PING, 0, 0, &[0; 7]), code::FRAME_SIZE_ERROR),
        (raw(kind::GOAWAY, 0, 1, &[0; 8]), code::PROTOCOL_ERROR),
        (raw(kind::WINDOW_UPDATE, 0, 0, &[0; 4]), code::PROTOCOL_ERROR),
        (raw(kind::WINDOW_UPDATE, 0, 0, &[0; 3]), code::FRAME_SIZE_ERROR),
        (raw(kind::WINDOW_UPDATE, 0, 0, &0x7fff_ffffu32.to_be_bytes()), code::FLOW_CONTROL_ERROR),
        (raw(kind::WINDOW_UPDATE, 0, 9, &1u32.to_be_bytes()), code::PROTOCOL_ERROR),
        (raw(kind::HEADERS, flag::END_HEADERS, 1, &[0xbe]), code::COMPRESSION_ERROR),
        (raw(kind::HEADERS, flag::END_HEADERS | flag::PADDED, 1, &[9, 0x82]), code::PROTOCOL_ERROR),
        (
            raw(kind::HEADERS, flag::END_HEADERS | flag::PRIORITY, 1, &[0, 0]),
            code::FRAME_SIZE_ERROR,
        ),
        (raw(kind::DATA, flag::PADDED, 1, &[]), code::FRAME_SIZE_ERROR),
        (raw(kind::DATA, 0, 1, &vec![0; 20_000]), code::FRAME_SIZE_ERROR),
    ];
    for (frame, want) in bad {
        let mut c = Client::new();
        // A stream 1 open, for the frames that need one.
        c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
        assert_eq!(failed(&c.conn.feed(&frame)), want, "{frame:?}");
    }
    // A preface that is not HTTP/2, and a first frame that is not SETTINGS.
    let mut conn = Connection::new(Settings::default());
    assert_eq!(failed(&conn.feed(b"GET / HTTP/1.1\r\n")), code::PROTOCOL_ERROR);
    let mut conn = Connection::new(Settings::default());
    assert_eq!(conn.feed(&PREFACE[..10]), []);
    let mut rest = PREFACE[10..].to_vec();
    rest.extend(raw(kind::PING, 0, 0, &[0; 8]));
    assert_eq!(failed(&conn.feed(&rest)), code::PROTOCOL_ERROR);
    // A stream id lower than one already used, and data past the window.
    let mut c = Client::new();
    request(&c.get(5, "/"));
    assert_eq!(failed(&c.get(3, "/")), code::PROTOCOL_ERROR);
    let mut c = Client::with(
        Settings { initial_window: DEFAULT_WINDOW, max_frame_size: 1 << 20, ..Settings::default() },
        &[],
    );
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    assert_eq!(
        failed(&c.conn.feed(&raw(kind::DATA, 0, 1, &vec![0; 70_000]))),
        code::FLOW_CONTROL_ERROR
    );
}

/// The frames of a pattern of abuse that came in one second, one after another, until the connection fails.
fn frames_until_calm(c: &mut Client, frame: impl Fn(u32) -> Vec<u8>) -> u32 {
    for n in 0..20_000 {
        let events = c.conn.feed(&frame(n));
        if matches!(events.last(), Some(Event::Failed { .. })) {
            assert_eq!(failed(&events), code::ENHANCE_YOUR_CALM);
            let away = c.out().pop().expect("a GOAWAY");
            assert_eq!(
                (away.kind, u32_at(&away.payload[4..])),
                (kind::GOAWAY, code::ENHANCE_YOUR_CALM)
            );
            return n;
        }
    }
    panic!("the server takes all of them");
}

#[test]
fn floods_of_frames_end_the_connection() {
    let update = |stream| raw(kind::WINDOW_UPDATE, 0, stream, &1_u32.to_be_bytes());
    let cases: [(Vec<u8>, u32, Abuse); 8] = [
        (raw(kind::PING, 0, 0, &[0; 8]), 10, Abuse::Pings),
        // The one of the start counts.
        (raw(kind::SETTINGS, 0, 0, &[]), 9, Abuse::Settings),
        (update(0), 1_000, Abuse::WindowUpdates),
        (raw(kind::PRIORITY, 0, 1, &[0, 0, 0, 0, 7]), 100, Abuse::Others),
        // PRIORITY_UPDATE (RFC 9218).
        (raw(0x10, 0, 0, &[0, 0, 0, 1]), 100, Abuse::Others),
        (raw(kind::DATA, 0, 1, &[]), 100, Abuse::Others),
        // Padding and no data.
        (raw(kind::DATA, flag::PADDED, 1, &[1, 0]), 100, Abuse::Others),
        (raw(kind::GOAWAY, 0, 0, &[0; 8]), 100, Abuse::Others),
    ];
    for (frame, taken, abuse) in cases {
        let mut c = Client::new();
        c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
        assert_eq!(
            (frames_until_calm(&mut c, |_| frame.clone()), c.conn.abuse()),
            (taken, Some(abuse))
        );
    }
}

#[test]
fn the_budget_of_a_client_comes_back_with_the_time() {
    let mut c = Client::new();
    let ping = raw(kind::PING, 0, 0, &[0; 8]);
    for second in 1..=5_u64 {
        c.conn.set_time(second * 1_000);
        assert!((0..10).all(|_| c.conn.feed(&ping).is_empty()), "second {second}");
    }
    // Half a second gives half of them, and a clock that goes back gives none.
    c.conn.set_time(5_500);
    c.conn.set_time(1_000);
    assert!((0..5).all(|_| c.conn.feed(&ping).is_empty()));
    assert_eq!(failed(&c.conn.feed(&ping)), code::ENHANCE_YOUR_CALM);
}

#[test]
fn rapid_resets_end_the_connection() {
    let mut c = Client::new();
    let get = [(":method", "GET"), (":scheme", "https"), (":path", "/")];
    for n in 0..100 {
        let stream = 2 * n + 1;
        request(&c.headers(stream, &get, true));
        let reset = c.conn.feed(&raw(kind::RST_STREAM, 0, stream, &code::CANCEL.to_be_bytes()));
        assert_eq!(reset, [Event::Reset { stream, code: code::CANCEL }]);
    }
    c.headers(201, &get, true);
    let events = c.conn.feed(&raw(kind::RST_STREAM, 0, 201, &code::CANCEL.to_be_bytes()));
    assert_eq!((failed(&events), c.conn.abuse()), (code::ENHANCE_YOUR_CALM, Some(Abuse::Resets)));
    // The ones that a client makes the server send count too.
    let mut c = Client::new();
    for n in 0..100 {
        assert_eq!(c.headers(2 * n + 1, &[(":method", "GET")], true), []);
    }
    let events = c.headers(201, &[(":method", "GET")], true);
    assert_eq!((failed(&events), c.conn.abuse()), (code::ENHANCE_YOUR_CALM, Some(Abuse::Resets)));
}

#[test]
fn a_list_of_fields_that_never_ends_closes_the_connection() {
    for piece in [&[0_u8; 1_000][..], &[]] {
        let mut c = Client::new();
        c.conn.feed(&raw(kind::HEADERS, 0, 1, &[0x82]));
        let taken = frames_until_calm(&mut c, |_| raw(kind::CONTINUATION, 0, 1, piece));
        assert!(taken > 10, "{taken}");
        assert_eq!(c.conn.abuse(), Some(Abuse::Continuations));
    }
}

#[test]
fn a_list_of_fields_in_pieces_never_holds_more_than_its_limit() {
    let mut c = Client::new();
    let max = Settings::default().max_header_list as usize * 2;
    c.conn.feed(&raw(kind::HEADERS, 0, 1, &[0x82]));
    for _ in 0..100 {
        c.conn.feed(&raw(kind::CONTINUATION, 0, 1, &[0; 16_000]));
        let held = c.conn.continuing.as_ref().map_or(0, |unfinished| unfinished.block.capacity());
        assert!(held <= 2 * max, "{held}");
    }
    assert_eq!(c.conn.abuse(), Some(Abuse::Continuations));
}

#[test]
fn a_small_list_of_fields_that_grows_in_the_table_closes_the_connection() {
    let mut c = Client::new();
    let name = [&[0x40, 0x7f, 0xa1, 0x1e][..], &[b'a'; 4_000], &[0]].concat();
    // Two bytes for each copy of the name: 24 MB of fields in a frame of 16 KiB.
    let block = [name, [0x7e, 0].repeat(6_000)].concat();
    let events = c.conn.feed(&raw(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1, &block));
    assert_eq!(failed(&events), code::ENHANCE_YOUR_CALM);
    assert_eq!(c.conn.abuse(), Some(Abuse::Fields));
}

#[test]
fn lists_of_fields_past_their_limit_count_as_resets() {
    let start = [(":method", "GET"), (":scheme", "https"), (":path", "/")];
    let long = "x".repeat(300);
    let large = [&start[..], &[("x-long", &long)]].concat();
    let many = [&start[..], &[("x-a", ""), ("x-b", "")]].concat();
    let settings = Settings { max_header_list: 300, max_fields: 1, ..Settings::default() };
    for fields in [&large, &many] {
        let mut c = Client::with(settings, &[]);
        let refused = |c: &mut Client, stream| {
            assert_eq!(c.headers(stream, fields, true), [Event::Refused { stream, status: 431 }]);
            c.conn.respond(stream, 431, &[], b"").expect("an open stream");
        };
        for n in 0..100 {
            refused(&mut c, 2 * n + 1);
        }
        // The time gives them back.
        c.conn.set_time(10);
        refused(&mut c, 201);
        let events = c.headers(203, fields, true);
        assert_eq!(
            (failed(&events), c.conn.abuse()),
            (code::ENHANCE_YOUR_CALM, Some(Abuse::Fields))
        );
    }
    // The trailers of a request count too.
    let mut c = Client::with(Settings { max_header_list: 300, ..Settings::default() }, &[]);
    for n in 0..101 {
        assert_eq!(c.conn.abuse(), None, "{n}");
        c.headers(2 * n + 1, &start, false);
        c.headers(2 * n + 1, &[("x-long", &long)], true);
        if c.conn.abuse().is_none() {
            c.conn.respond(2 * n + 1, 200, &[], b"").expect("an open stream");
        }
    }
    assert_eq!(c.conn.abuse(), Some(Abuse::Fields));
}

#[test]
fn the_table_of_hpack_is_the_one_announced() {
    let settings = Settings { header_table: 256, ..Settings::default() };
    let mut conn = Connection::new(settings);
    let announced = frames(&conn.take_output()).remove(0).payload;
    let table = [0, 1, 0, 0, 1, 0];
    assert!(announced.chunks(6).any(|item| item == table), "{announced:?}");
    // A client that makes it larger breaks the compression (RFC 7541, section 6.3).
    let mut c = Client::with(settings, &[]);
    assert_eq!(
        failed(&c.conn.feed(&raw(kind::HEADERS, flag::END_HEADERS, 1, &[0x3f, 0xe1, 0x1f]))),
        code::COMPRESSION_ERROR
    );
    assert_eq!(c.conn.abuse(), Some(Abuse::Fields));
}

#[test]
fn a_client_that_reads_may_update_its_windows_for_each_frame() {
    let mut c = Client::with(Settings::default(), &[(setting::INITIAL_WINDOW_SIZE, 1)]);
    request(&c.get(1, "/"));
    c.conn.respond(1, 200, &[], &[b'x'; 3_000]).expect("open");
    // One byte for each update: more updates than the budget of the second.
    let update = raw(kind::WINDOW_UPDATE, 0, 1, &1_u32.to_be_bytes());
    for left in (0..2_999).rev() {
        assert_eq!(c.conn.feed(&update), []);
        assert_eq!(c.conn.pending(1), left);
    }
}

#[test]
fn an_answer_that_its_client_does_not_read_is_reset() {
    let mut c = Client::with(Settings::default(), &[(setting::INITIAL_WINDOW_SIZE, 2)]);
    assert_eq!(c.conn.stalled_since_ms(), None);
    for (stream, at) in [(1, 1_000), (3, 2_000)] {
        c.conn.set_time(at);
        request(&c.get(stream, "/"));
        c.conn.respond(stream, 200, &[], b"hello").expect("open");
    }
    assert_eq!(c.conn.stalled_since_ms(), Some(1_000));
    // A byte of the first one does not end its wait, and the rest of it does.
    c.conn.set_time(3_000);
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &1_u32.to_be_bytes()));
    assert_eq!(c.conn.stalled_since_ms(), Some(1_000));
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &9_u32.to_be_bytes()));
    assert_eq!(c.conn.stalled_since_ms(), Some(2_000));
    assert_eq!(c.conn.reset_stalled(1_999), []);
    assert_eq!(c.conn.reset_stalled(2_000), [Event::Reset { stream: 3, code: code::CANCEL }]);
    assert_eq!((c.conn.stalled_since_ms(), c.conn.abuse()), (None, None));
}

#[test]
fn stream_level_errors_reset_only_their_stream() {
    let mut c = Client::new();
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    c.out();
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &0u32.to_be_bytes()));
    assert_eq!(c.out()[0].kind, kind::RST_STREAM);
    c.headers(3, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    c.out();
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 3, &0x7fff_ffffu32.to_be_bytes()));
    assert_eq!(c.out().last().map(|f| u32_at(&f.payload)), Some(code::FLOW_CONTROL_ERROR));
    c.headers(5, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    c.conn.feed(&raw(kind::PRIORITY, 0, 5, &[0; 4]));
    assert_eq!(c.out().last().map(|f| u32_at(&f.payload)), Some(code::FRAME_SIZE_ERROR));
    // A stream that depends on itself.
    let block = c.block(&[(":method", "GET"), (":scheme", "https"), (":path", "/")]);
    let mut p = 7u32.to_be_bytes().to_vec();
    p.push(16);
    p.extend_from_slice(&block);
    assert_eq!(
        c.conn.feed(&raw(
            kind::HEADERS,
            flag::END_HEADERS | flag::END_STREAM | flag::PRIORITY,
            7,
            &p
        )),
        []
    );
    assert_eq!(
        c.out().last().map(|f| (f.stream, u32_at(&f.payload))),
        Some((7, code::PROTOCOL_ERROR))
    );
    // Trailers without END_STREAM are a malformed request (RFC 9113, section 8.1).
    c.headers(9, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    let block = c.block(&[("x-t", "1")]);
    assert_eq!(c.conn.feed(&raw(kind::HEADERS, flag::END_HEADERS, 9, &block)), []);
    assert_eq!(
        c.out().last().map(|f| (f.stream, u32_at(&f.payload))),
        Some((9, code::PROTOCOL_ERROR))
    );
    // HEADERS on a stream the client ended, and a bad PRIORITY of an idle one, end the connection.
    request(&c.get(11, "/"));
    assert_eq!(failed(&c.headers(11, &[("x-t", "1")], true)), code::STREAM_CLOSED);
    let mut c = Client::new();
    assert_eq!(failed(&c.conn.feed(&raw(kind::PRIORITY, 0, 5, &[0; 4]))), code::FRAME_SIZE_ERROR);
    // A WINDOW_UPDATE of a closed stream is ignored.
    let mut c = Client::new();
    request(&c.get(1, "/"));
    c.conn.respond(1, 204, &[], b"").expect("respond succeeds");
    assert_eq!(c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &1u32.to_be_bytes())), []);
    assert_eq!(c.conn.feed(&raw(kind::RST_STREAM, 0, 1, &0u32.to_be_bytes())), []);
}

#[test]
fn the_peer_table_size_setting_reaches_the_encoder() {
    let mut c = Client::with(Settings::default(), &[(setting::HEADER_TABLE_SIZE, 0)]);
    request(&c.get(1, "/"));
    c.conn.respond(1, 200, &[("x-a".into(), "1".into())], b"").expect("respond succeeds");
    let out = c.out();
    // A size update to 0 opens the block.
    assert_eq!(out[0].payload[0], 0x20);
}

#[test]
fn the_protocol_comes_from_alpn_or_the_preface() {
    assert_eq!(negotiated(Some(b"h2")), Protocol::Http2);
    assert_eq!(negotiated(Some(b"http/1.1")), Protocol::Http1);
    assert_eq!(negotiated(None), Protocol::Http1);
    assert_eq!(sniff(b""), None);
    assert_eq!(sniff(b"PRI * HTTP/2"), None);
    assert_eq!(sniff(PREFACE), Some(Protocol::Http2));
    assert_eq!(sniff(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\0\0"), Some(Protocol::Http2));
    assert_eq!(sniff(b"GET / HTTP/1.1"), Some(Protocol::Http1));
    assert_eq!(sniff(b"P"), None);
    assert_eq!(sniff(b"PUT"), Some(Protocol::Http1));
}

#[test]
fn more_violations_and_their_acceptable_neighbours() {
    // A GOAWAY shorter than its 8 fixed bytes.
    let mut c = Client::new();
    assert_eq!(failed(&c.conn.feed(&raw(kind::GOAWAY, 0, 0, &[0; 7]))), code::FRAME_SIZE_ERROR);
    // ENABLE_PUSH 0 is what a client sends; it is accepted.
    let mut c = Client::with(Settings::default(), &[(setting::ENABLE_PUSH, 0)]);
    let (stream, _) = request(&c.get(1, "/"));
    assert_eq!(stream, 1);
    // A CONTINUATION of another stream while a block is open.
    let mut c = Client::new();
    let block = c.block(&[(":method", "GET"), (":scheme", "https"), (":path", "/")]);
    assert_eq!(c.conn.feed(&raw(kind::HEADERS, 0, 1, &block)), []);
    assert_eq!(
        failed(&c.conn.feed(&raw(kind::CONTINUATION, flag::END_HEADERS, 3, &[]))),
        code::PROTOCOL_ERROR
    );
    // A new initial window that takes an open stream's window above 2^31 - 1.
    let mut c = Client::new();
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    assert_eq!(c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 1, &0x7fff_0000u32.to_be_bytes())), []);
    let mut p = setting::INITIAL_WINDOW_SIZE.to_be_bytes().to_vec();
    p.extend_from_slice(&0x7fff_ffffu32.to_be_bytes());
    assert_eq!(failed(&c.conn.feed(&raw(kind::SETTINGS, 0, 0, &p))), code::FLOW_CONTROL_ERROR);
}

#[test]
fn trailers_end_the_stream_and_nothing_else() {
    // Trailers without END_STREAM reset the stream.
    let mut c = Client::new();
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    c.out();
    assert_eq!(c.headers(1, &[("x-trailer", "1")], false), []);
    assert_eq!(c.out()[0].kind, kind::RST_STREAM);
    // Trailers of a refused stream end it without a request.
    let settings = Settings { max_body: 1, ..Settings::default() };
    let mut c = Client::with(settings, &[]);
    c.headers(1, &[(":method", "POST"), (":scheme", "https"), (":path", "/")], false);
    assert_eq!(
        c.conn.feed(&raw(kind::DATA, 0, 1, b"ab")),
        [Event::Refused { stream: 1, status: 413 }]
    );
    assert_eq!(c.headers(1, &[("x-trailer", "1")], true), []);
}

/// The streams of the frames of data of the answers of `body` bytes to `asked`, streams with their field `priority`, and
/// whether each frame ends its answer. The window of the connection opens `window` bytes each time.
fn turns(
    asked: &[(u32, &str)],
    updates: &[(u32, &str)],
    body: usize,
    window: u32,
) -> Vec<(u32, bool)> {
    let mut c = Client::with(Settings::default(), &[(setting::INITIAL_WINDOW_SIZE, 1 << 20)]);
    let update = |c: &mut Client, id: u32, value: &str| {
        let payload = [&id.to_be_bytes()[..], value.as_bytes()].concat();
        assert_eq!(c.conn.feed(&raw(kind::PRIORITY_UPDATE, 0, 0, &payload)), []);
    };
    for (id, value) in updates.iter().filter(|(id, _)| id % 4 == 1) {
        update(&mut c, *id, value);
    }
    for (id, value) in asked {
        let get = [(":method", "GET"), (":scheme", "https"), (":path", "/"), ("priority", *value)];
        request(&c.headers(*id, &get, true));
    }
    for (id, value) in updates.iter().filter(|(id, _)| id % 4 == 3) {
        update(&mut c, *id, value);
    }
    // One answer takes the whole window of the connection.
    request(&c.get(999, "/"));
    c.conn.respond(999, 200, &[], &vec![b'x'; DEFAULT_WINDOW as usize]).expect("open");
    for (id, _) in asked {
        c.conn.respond(*id, 200, &[], &vec![b'x'; body]).expect("open");
    }
    c.out();
    let mut sent = Vec::new();
    while asked.iter().any(|(id, _)| c.conn.pending(*id) > 0) {
        c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 0, &window.to_be_bytes()));
        let data = c.out().into_iter().filter(|f| f.kind == kind::DATA);
        sent.extend(data.map(|f| (f.stream, f.flags & flag::END_STREAM != 0)));
    }
    sent
}

#[test]
fn the_most_urgent_answers_go_first() {
    let asked = [(1, "u=5"), (3, ""), (5, "u=0"), (7, "u=9, i=2, other;u=1"), (9, "u=1;x=2")];
    let ends = [5, 9, 3, 7, 1].map(|id| [(id, false), (id, true)]).concat();
    assert_eq!(turns(&asked, &[], 200, 100), ends);
}

#[test]
fn incremental_answers_share_the_window() {
    let asked = [(1, "i"), (3, "i=?1"), (5, "i=?0"), (7, "u=3, i")];
    let shared = [(1, false), (3, false), (7, false), (1, true), (3, true), (7, true)];
    assert_eq!(turns(&asked, &[], 200, 100), [&[(5, false), (5, true)][..], &shared].concat());
    // A window with room for a frame of each one lets all of them go at once.
    let whole = [(1, true), (3, true)];
    assert_eq!(turns(&asked[..2], &[], 200, 1_000), whole);
}

#[test]
fn a_client_may_change_the_priority_of_a_stream() {
    // That of 5 comes before the stream and goes before its field, and that of 3 comes after.
    let asked = [(1, ""), (3, ""), (5, "u=7")];
    let sent = turns(&asked, &[(3, "u=1"), (5, "u=2")], 100, 100);
    assert_eq!(sent, [(3, true), (5, true), (1, true)]);
    let bad =
        [(1, vec![0, 0, 0, 1], code::PROTOCOL_ERROR), (0, vec![0; 3], code::FRAME_SIZE_ERROR)];
    for (stream, payload, want) in
        [&bad[..], &[(0, vec![0, 0, 0, 2], code::PROTOCOL_ERROR)]].concat()
    {
        let mut c = Client::new();
        assert_eq!(failed(&c.conn.feed(&raw(kind::PRIORITY_UPDATE, 0, stream, &payload))), want);
    }
    // The connection keeps those of as many streams as may be open.
    let mut c = Client::with(Settings { max_concurrent_streams: 2, ..Settings::default() }, &[]);
    for id in [1_u32, 3, 3, 5] {
        c.conn.feed(&raw(kind::PRIORITY_UPDATE, 0, 0, &id.to_be_bytes()));
    }
    assert_eq!(c.conn.early.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [3, 5]);
    request(&c.get(3, "/"));
    assert_eq!(c.conn.early.len(), 1);
    // One of a stream that closed changes nothing.
    c.conn.feed(&raw(kind::PRIORITY_UPDATE, 0, 0, &1_u32.to_be_bytes()));
    assert_eq!(c.conn.early.len(), 1);
}

#[test]
fn a_program_may_change_the_priority_of_its_answer() {
    let mut c = Client::with(Settings::default(), &[(setting::INITIAL_WINDOW_SIZE, 1 << 20)]);
    for id in [1, 3, 5] {
        request(&c.get(id, "/"));
    }
    c.conn.respond(1, 200, &[], &vec![b'x'; DEFAULT_WINDOW as usize]).expect("open");
    c.conn.respond(3, 200, &[], b"later").expect("open");
    c.conn.respond(5, 200, &[("Priority".into(), "u=0".into())], b"first").expect("open");
    c.out();
    c.conn.feed(&raw(kind::WINDOW_UPDATE, 0, 0, &5_u32.to_be_bytes()));
    assert_eq!(c.out().iter().map(|f| f.stream).collect::<Vec<_>>(), [5]);
}
