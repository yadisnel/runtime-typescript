//! The client against the server of this crate, and against frames that no server should send.

use super::*;
use crate::http1::Request;
use crate::http2::{self, Connection};

const GET: (&str, &str, &str, &str) = ("GET", "https", "a.test", "/x?y");
const POST: (&str, &str, &str, &str) = ("POST", "https", "a.test", "/");

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect()
}

/// Carries the bytes of each side to the other until neither has more; what each one gave.
fn exchange(client: &mut Client, server: &mut Connection) -> (Vec<Event>, Vec<http2::Event>) {
    let (mut answers, mut requests) = (Vec::new(), Vec::new());
    loop {
        let (sent, received) = (client.take_output(), server.take_output());
        if sent.is_empty() && received.is_empty() {
            return (answers, requests);
        }
        requests.extend(server.feed(&sent));
        answers.extend(client.feed(&received));
    }
}

fn request_of(events: &[http2::Event]) -> (u32, &Request) {
    match events {
        [http2::Event::Request { stream, request }] => (*stream, request),
        other => panic!("{other:?}"),
    }
}

/// A client that has the settings of its server, with nothing left to write.
fn connected() -> Client {
    let mut client = Client::new(Settings::default());
    client.take_output();
    assert_eq!(client.feed(&written(kind::SETTINGS, 0, 0, &[])), []);
    client.take_output();
    client
}

fn written(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    frame(&mut out, kind, flags, stream, payload);
    out
}

fn answer(stream: u32, status: &str, extra: &[(&str, &str)], end: bool) -> Vec<u8> {
    let mut all = vec![Field::new(":status", status)];
    all.extend(extra.iter().map(|(name, value)| Field::new(*name, *value)));
    let block = hpack::Encoder::new().encode(&all);
    let end = if end { flag::END_STREAM } else { 0 };
    written(kind::HEADERS, flag::END_HEADERS | end, stream, &block)
}

fn head(stream: u32, status: u16) -> Event {
    Event::Head { stream, status, headers: Vec::new() }
}

#[test]
fn a_request_goes_whole_and_its_answer_comes_back() {
    let (mut client, mut server) =
        (Client::new(Settings::default()), Connection::new(http2::Settings::default()));
    let headers =
        fields(&[("Accept", " a "), ("Host", "other"), ("Connection", "close"), ("TE", "gzip")]);
    let stream = client.request(GET, &headers, true).expect("room");
    let (_, requests) = exchange(&mut client, &mut server);
    let (id, request) = request_of(&requests);
    assert_eq!((id, request.method.as_str(), request.target.as_str()), (stream, "GET", "/x?y"));
    assert_eq!(request.headers, fields(&[("host", "a.test"), ("accept", "a")]));

    server.respond(id, 200, &fields(&[("x", "1")]), b"body").expect("an open stream");
    let (answers, _) = exchange(&mut client, &mut server);
    let headers = fields(&[("x", "1"), ("content-length", "4")]);
    let data = b"body".to_vec();
    let expected = [
        Event::Head { stream, status: 200, headers },
        Event::Data { stream, data },
        Event::End { stream },
    ];
    assert_eq!((answers.as_slice(), client.running()), (&expected[..], 0));
    assert_eq!(client.request(GET, &[], true), Some(stream + 2), "the connection goes on");
}

#[test]
fn a_field_of_http2_has_a_character_for_each_byte() {
    let mut client = connected();
    let stream = client.request(GET, &fields(&[("x", "\u{e9}")]), true).expect("room");
    let sent = client.take_output();
    let sent = hpack::Decoder::new(1 << 12, 1 << 14).decode(&sent[FRAME_HEADER..]);
    assert_eq!(sent.expect("a block").last(), Some(&Field::new("x", b"\xe9")));

    let block = [Field::new(":status", "200"), Field::new("x", b"\xe9")];
    let block = hpack::Encoder::new().encode(&block);
    let answer = written(kind::HEADERS, flag::END_HEADERS, stream, &block);
    let headers = fields(&[("x", "\u{e9}")]);
    assert_eq!(client.feed(&answer), [Event::Head { stream, status: 200, headers }]);

    let mut server = Connection::new(http2::Settings::default());
    let (mut client, headers) = (Client::new(Settings::default()), fields(&[("x", "\u{e9}")]));
    let stream = client.request(GET, &headers, true).expect("room");
    let (_, requests) = exchange(&mut client, &mut server);
    assert_eq!(request_of(&requests).1.headers[1..], headers);
    server.respond(stream, 200, &headers, b"").expect("an open stream");
    let block = server.take_output();
    let block = hpack::Decoder::new(1 << 12, 1 << 14).decode(&block[FRAME_HEADER..]);
    assert!(block.expect("a block").contains(&Field::new("x", b"\xe9")));
}

#[test]
fn a_long_body_waits_for_the_windows_of_the_server() {
    let settings = http2::Settings { initial_window: 70_000, ..http2::Settings::default() };
    let (mut client, mut server) = (Client::new(Settings::default()), Connection::new(settings));
    let body: Vec<u8> =
        (0..300_000_u32).map(|at| u8::try_from(at % 251).expect("a byte")).collect();
    let stream = client.request(POST, &[], false).expect("room");
    client.send(stream, &body[..100], false);
    client.send(stream, &body[100..], true);
    assert!(client.pending(stream) > 200_000, "the window of the start is of 65535 bytes");
    let (_, requests) = exchange(&mut client, &mut server);
    assert!(request_of(&requests).1.body == body, "the body arrives whole");
    client.send(stream, b"more", true);
    assert_eq!(client.pending(stream), 0, "nothing goes after the end");
}

#[test]
fn an_answer_waits_for_its_reader() {
    let settings = Settings { window: 10, ..Settings::default() };
    let (mut client, mut server) =
        (Client::new(settings), Connection::new(http2::Settings::default()));
    let stream = client.request(GET, &[], true).expect("room");
    exchange(&mut client, &mut server);
    server.respond(stream, 200, &[], b"0123456789abc").expect("an open stream");
    let (first, _) = exchange(&mut client, &mut server);
    assert_eq!(first[1..], [Event::Data { stream, data: b"0123456789".to_vec() }]);
    client.taken(stream, 10);
    let (last, _) = exchange(&mut client, &mut server);
    assert_eq!(last, [Event::Data { stream, data: b"abc".to_vec() }, Event::End { stream }]);
}

#[test]
fn a_cancelled_request_stops_the_server_and_its_answer_is_ignored() {
    let (mut client, mut server) =
        (Client::new(Settings::default()), Connection::new(http2::Settings::default()));
    let stream = client.request(GET, &[], true).expect("room");
    exchange(&mut client, &mut server);
    server.respond(stream, 200, &[], b"late").expect("an open stream");
    client.cancel(stream);
    let (answers, _) = exchange(&mut client, &mut server);
    assert_eq!((answers, client.running()), (vec![], 0));
    assert!(client.has_room());
}

#[test]
fn the_server_says_how_many_requests_run_at_once() {
    let mut client = connected();
    let limit = [&setting::MAX_CONCURRENT_STREAMS.to_be_bytes()[..], &1_u32.to_be_bytes()].concat();
    client.feed(&written(kind::SETTINGS, 0, 0, &limit));
    assert_eq!(client.request(GET, &[], true), Some(1));
    assert_eq!((client.request(GET, &[], true), client.is_open()), (None, true));
    assert_eq!(client.feed(&answer(1, "204", &[], true)), [head(1, 204), Event::End { stream: 1 }]);
    assert_eq!(client.request(GET, &[], true), Some(3));
}

#[test]
fn a_server_that_goes_away_leaves_the_requests_it_did_not_see() {
    let mut client = connected();
    for _ in 0..3 {
        client.request(GET, &[], true).expect("room");
    }
    let payload = [3_u32.to_be_bytes(), 0_u32.to_be_bytes()].concat();
    let events = client.feed(&written(kind::GOAWAY, 0, 0, &payload));
    assert_eq!(
        events,
        [Event::GoAway { code: 0 }, Event::Reset { stream: 5, code: code::REFUSED_STREAM }]
    );
    assert_eq!((client.is_open(), client.is_closed(), client.running()), (false, false, 2));
    client.feed(&[answer(1, "200", &[], true), answer(3, "200", &[], true)].concat());
    assert!(client.is_closed());
}

#[test]
fn interim_answers_and_trailers_are_not_the_answer() {
    let mut client = connected();
    client.request(GET, &[], true).expect("room");
    let trailers = hpack::Encoder::new().encode(&[Field::new("checksum", "1")]);
    let bytes = [
        answer(1, "103", &[("link", "a")], false),
        answer(1, "200", &[], false),
        written(kind::DATA, flag::PADDED, 1, b"\x02ok\0\0"),
        written(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1, &trailers),
    ];
    // Byte by byte, as the network may bring them.
    let events: Vec<Event> = bytes.concat().iter().flat_map(|byte| client.feed(&[*byte])).collect();
    assert_eq!(
        events,
        [head(1, 200), Event::Data { stream: 1, data: b"ok".to_vec() }, Event::End { stream: 1 }]
    );
}

#[test]
fn the_answer_to_a_head_has_the_length_of_a_body_that_does_not_come() {
    for (method, status) in [("HEAD", "200"), ("GET", "304")] {
        let mut client = connected();
        client.request((method, "https", "a", "/"), &[], true).expect("room");
        let events = client.feed(&answer(1, status, &[("content-length", "9")], true));
        assert_eq!(events.last(), Some(&Event::End { stream: 1 }), "{method} {status}");
    }
}

/// What breaks a request and not the connection (RFC 9113, sections 5.1, 8.1 and 8.3.2).
#[test]
fn a_wrong_answer_ends_its_request_alone() {
    let (whole, data) = (answer(1, "200", &[], false), |bytes: &[u8]| {
        written(kind::DATA, flag::END_STREAM, 1, bytes)
    });
    let of_length = answer(1, "200", &[("content-length", "3")], false);
    let wrong = [
        data(b"before the head"),
        answer(1, "20", &[], true),
        answer(1, "200", &[(":path", "/")], true),
        answer(1, "200", &[("Upper", "1")], true),
        answer(1, "200", &[("connection", "close")], true),
        answer(1, "103", &[], true),
        answer(1, "101", &[], false),
        [of_length.clone(), data(b"four")].concat(),
        [of_length, data(b"2!")].concat(),
        [whole.clone(), whole].concat(),
        written(kind::WINDOW_UPDATE, 0, 1, &[0; 4]),
    ];
    for bytes in wrong {
        let mut client = connected();
        client.request(GET, &[], true).expect("room");
        let events = client.feed(&bytes);
        assert_eq!(
            events.last(),
            Some(&Event::Reset { stream: 1, code: code::PROTOCOL_ERROR }),
            "{bytes:?}"
        );
        assert!(client.has_room() && !client.take_output().is_empty());
    }
}

/// What breaks the connection (RFC 9113, sections 4 to 6).
#[test]
fn a_server_that_breaks_the_protocol_ends_the_connection() {
    let push = [&setting::ENABLE_PUSH.to_be_bytes()[..], &1_u32.to_be_bytes()].concat();
    let window =
        [&setting::INITIAL_WINDOW_SIZE.to_be_bytes()[..], &u32::MAX.to_be_bytes()].concat();
    let small = [&setting::MAX_FRAME_SIZE.to_be_bytes()[..], &1_u32.to_be_bytes()].concat();
    let wrong = [
        (written(kind::SETTINGS, 0, 0, &push), code::PROTOCOL_ERROR),
        (written(kind::SETTINGS, 0, 0, &window), code::FLOW_CONTROL_ERROR),
        (written(kind::SETTINGS, 0, 0, &small), code::PROTOCOL_ERROR),
        (written(kind::SETTINGS, 0, 0, &[0; 5]), code::FRAME_SIZE_ERROR),
        (written(kind::SETTINGS, 0, 1, &[]), code::PROTOCOL_ERROR),
        (written(kind::PING, 0, 0, &[0; 7]), code::FRAME_SIZE_ERROR),
        (written(kind::GOAWAY, 0, 0, &[0; 7]), code::FRAME_SIZE_ERROR),
        (written(kind::PUSH_PROMISE, 0, 1, &[0; 4]), code::PROTOCOL_ERROR),
        (written(kind::WINDOW_UPDATE, 0, 0, &[0; 4]), code::PROTOCOL_ERROR),
        (written(kind::WINDOW_UPDATE, 0, 0, &LAST_STREAM.to_be_bytes()), code::FLOW_CONTROL_ERROR),
        (written(kind::DATA, 0, 0, b"x"), code::PROTOCOL_ERROR),
        (written(kind::DATA, 0, 3, b"x"), code::PROTOCOL_ERROR),
        (written(kind::DATA, flag::PADDED, 1, &[9]), code::PROTOCOL_ERROR),
        (written(kind::RST_STREAM, 0, 1, &[0; 3]), code::FRAME_SIZE_ERROR),
        (written(kind::HEADERS, flag::END_HEADERS, 1, &[0x80]), code::COMPRESSION_ERROR),
        (written(kind::HEADERS, flag::END_HEADERS, 2, &[]), code::PROTOCOL_ERROR),
        (written(kind::CONTINUATION, 0, 1, &[]), code::PROTOCOL_ERROR),
        (
            [written(kind::HEADERS, 0, 1, &[]), written(kind::PING, 0, 0, &[0; 8])].concat(),
            code::PROTOCOL_ERROR,
        ),
        (written(kind::DATA, 0, 1, &vec![0; 16_385]), code::FRAME_SIZE_ERROR),
    ];
    for (bytes, code) in wrong {
        let mut client = connected();
        client.request(GET, &[], true).expect("room");
        assert_eq!(
            client.feed(&bytes),
            [Event::Failed { code }],
            "{:?}",
            &bytes[..bytes.len().min(20)]
        );
        assert!(client.is_closed() && !client.has_room() && client.running() == 0);
        assert_eq!(client.feed(b"more"), []);
    }
    let mut client = Client::new(Settings::default());
    assert_eq!(
        client.feed(b"HTTP/1.1 400 Bad Request\r\n"),
        [Event::Failed { code: code::FRAME_SIZE_ERROR }]
    );
}

#[test]
fn a_list_of_fields_that_never_ends_is_refused() {
    let mut client = connected();
    client.request(GET, &[], true).expect("room");
    let start = client.feed(&written(kind::HEADERS, 0, 1, &[0; 1]));
    assert_eq!(start, []);
    let empty = written(kind::CONTINUATION, 0, 1, &[]);
    let last = (0..20_000).find_map(|_| client.feed(&empty).pop());
    assert_eq!(last, Some(Event::Failed { code: code::ENHANCE_YOUR_CALM }));
}

#[test]
fn a_server_that_needs_no_more_of_the_request_answers_before_its_end() {
    let mut client = connected();
    let stream = client.request(POST, &[], false).expect("room");
    let stop = written(kind::RST_STREAM, 0, stream, &code::NO_ERROR.to_be_bytes());
    let events = client.feed(&[answer(stream, "413", &[], true), stop].concat());
    assert_eq!(events, [head(stream, 413), Event::End { stream }]);
    assert_eq!(client.running(), 0);
    client.request(POST, &[], false).expect("room");
    let reset = client.feed(&written(kind::RST_STREAM, 0, stream + 2, &code::CANCEL.to_be_bytes()));
    assert_eq!(reset, [Event::Reset { stream: stream + 2, code: code::CANCEL }]);
}

#[test]
fn a_ping_is_answered_and_its_answer_is_not() {
    let mut client = connected();
    client.feed(&written(kind::PING, 0, 0, b"12345678"));
    assert_eq!(client.take_output(), written(kind::PING, flag::ACK, 0, b"12345678"));
    client.feed(&written(kind::PING, flag::ACK, 0, b"12345678"));
    assert!(client.take_output().is_empty());
}

#[test]
fn a_small_list_of_fields_that_grows_in_the_table_closes_the_connection() {
    let mut client = connected();
    let stream = client.request(GET, &[], true).expect("room");
    let name = [&[0x40, 0x7f, 0xa1, 0x1e][..], &[b'a'; 4_000], &[0]].concat();
    let block = [name, [0x7e, 0].repeat(6_000)].concat();
    let events = client.feed(&written(kind::HEADERS, flag::END_HEADERS, stream, &block));
    assert_eq!(events, [Event::Failed { code: code::ENHANCE_YOUR_CALM }]);
}
