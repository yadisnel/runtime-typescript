//! What the grammars of RFC 9110, 9112, 9113 and 7541 refuse and a lenient reader would take: each case
//! is a way to make two readers of the same bytes see different messages, or to add a field to an answer.

use rt_http_proto::hpack::{Decoder, Encoder, Field, HpackError};
use rt_http_proto::http1::{HttpError, Limits, Request, ResponseReader, chunk};
use rt_http_proto::http2::{Connection, Event, PREFACE, Settings, code, flag, kind};
use rt_http_proto::limits::{HEADER_TIMEOUT_MS, IDLE_TIMEOUT_MS, MAX_PIPELINED};
use rt_http_proto::server::{Conn, Incoming, Response, Settings as ConnSettings};
use rt_http_proto::server1::RequestReader;
use rt_http_proto::sse;

/// The status that refuses `bytes`, or 200 when they are a whole request.
fn status(bytes: &[u8]) -> u16 {
    match RequestReader::default().feed(bytes) {
        Ok(Some(_)) => 200,
        Ok(None) => 0,
        Err(e) => e.status,
    }
}

fn post(fields: &str, body: &str) -> Vec<u8> {
    format!("POST / HTTP/1.1\r\nHost: a\r\n{fields}\r\n{body}").into_bytes()
}

fn chunked(body: &str) -> u16 {
    status(&post("Transfer-Encoding: chunked\r\n", body))
}

#[test]
fn a_chunk_line_is_hexadecimal_digits_and_an_extension_of_text() {
    assert_eq!(chunked("3\r\nabc\r\n0\r\n\r\n"), 200);
    assert_eq!(chunked("0003 ;a=\"b\"\r\nabc\r\n0\r\n\r\n"), 200);
    for bad in
        ["+3\r\nabc", "-0\r\n\r\n", " 3\r\nabc", "\r\n", ";a\r\n", "0x3\r\nabc", "3 a\r\nabc"]
    {
        assert_eq!(chunked(bad), 400, "{bad:?}");
    }
    assert_eq!(chunked("3;a\nb\r\nabc\r\n0\r\n\r\n"), 400, "a bare LF in an extension");
    assert_eq!(chunked("3;a\rb\r\nabc\r\n0\r\n\r\n"), 400, "a bare CR in an extension");
}

#[test]
fn trailers_are_fields_with_a_limit() {
    assert_eq!(chunked("0\r\nA: b\r\n\r\n"), 200);
    for bad in [
        "0\r\nno colon\r\n\r\n",
        "0\r\nA : b\r\n\r\n",
        "0\r\nA: b\nC: d\r\n\r\n",
        "0\r\n A: b\r\n\r\n",
    ] {
        assert_eq!(chunked(bad), 400, "{bad:?}");
    }
    let many = format!("0\r\n{}\r\n", "A: 0123456789\r\n".repeat(10_000));
    assert_eq!(chunked(&many), 431);
}

#[test]
fn a_chunk_line_over_the_limit_gives_the_same_status_whole_or_in_pieces() {
    let limits = Limits { max_head: 64, ..Limits::default() };
    let request = post("Transfer-Encoding: chunked\r\n", &format!("{}\r\n", "x".repeat(64)));
    for size in [1, request.len()] {
        let mut reader = RequestReader::new(limits);
        let refused = request.chunks(size).find_map(|piece| reader.feed(piece).err());
        assert_eq!(refused.map(|refused| refused.status), Some(431), "{size}");
    }
}

#[test]
fn chunk_extensions_have_a_limit_over_the_whole_body() {
    let body = format!("{}0\r\n\r\n", format!("1;{}\r\na\r\n", "x".repeat(1_000)).repeat(500));
    assert_eq!(chunked(&body), 431);
}

#[test]
fn the_transfer_coding_is_read_from_all_its_fields() {
    let te = |fields: &str| status(&post(fields, "0\r\n\r\n"));
    assert_eq!(te("Transfer-Encoding: Chunked\r\n"), 200);
    // Chunked is not the last coding: the length of the body is unknown (RFC 9112, section 6.3).
    assert_eq!(te("Transfer-Encoding: chunked\r\nTransfer-Encoding: identity\r\n"), 400);
    assert_eq!(te("Transfer-Encoding: chunked, gzip\r\n"), 400);
    assert_eq!(te("Transfer-Encoding: gzip\r\n"), 400);
    assert_eq!(te("Transfer-Encoding: chunked, chunked\r\n"), 400);
    assert_eq!(te("Transfer-Encoding: \r\n"), 400);
    assert_eq!(te("Transfer-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n"), 501);
    let old = b"POST / HTTP/1.0\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n";
    assert_eq!(status(old), 400, "HTTP/1.0 has no transfer codings (RFC 9112, section 6.1)");
    let answer = |head: &str| ResponseReader::new(Limits::default()).feed(head.as_bytes());
    for bad in [
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: identity\r\n\r\n",
        "HTTP/1.0 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
    ] {
        assert!(matches!(answer(bad), Err(HttpError::Malformed(_))), "{bad:?}");
    }
}

#[test]
fn only_spaces_and_tabs_go_around_a_coding_or_an_option() {
    for space in ["\u{a0}", "\u{85}", "\u{2003}", "\u{3000}"] {
        for coding in [format!("{space}chunked"), format!("chunked{space}")] {
            let fields = format!("Transfer-Encoding: {coding}\r\n");
            assert_eq!(status(&post(&fields, "0\r\n\r\n")), 400, "{coding:?}");
        }
        let head = format!("GET / HTTP/1.1\r\nHost: a\r\nConnection: close{space}\r\n\r\n");
        let r = RequestReader::default().feed(head.as_bytes()).expect("a request").expect("whole");
        assert!(r.keep_alive, "{space:?}");
    }
    assert_eq!(status(&post("Transfer-Encoding: \t chunked\t \r\n", "0\r\n\r\n")), 200);
}

#[test]
fn the_connection_options_are_read_from_all_their_fields() {
    let bytes = b"GET / HTTP/1.1\r\nHost: a\r\nConnection: x\r\nConnection: Close\r\n\r\n";
    let r = RequestReader::default().feed(bytes).expect("a request").expect("whole");
    assert!(!r.keep_alive);
}

#[test]
fn a_host_that_is_not_one_is_refused() {
    for good in ["a", "a:80", "[::1]:80", "a-b.c", ""] {
        assert_eq!(
            status(format!("GET / HTTP/1.1\r\nHost: {good}\r\n\r\n").as_bytes()),
            200,
            "{good:?}"
        );
    }
    for bad in ["a b", "a/b", "u@a", "a?b", "a#b", "a\\b"] {
        let head = format!("GET / HTTP/1.1\r\nHost: {bad}\r\n\r\n");
        assert_eq!(status(head.as_bytes()), 400, "{bad:?}");
    }
}

#[test]
fn an_answer_with_control_characters_is_refused() {
    for bad in [
        "HTTP/1.1 200 O\x01K\r\n\r\n",
        "HTTP/1.1 200 OK\r\nA: b\x00\r\n\r\n",
        "HTTP/1.1 200 OK\r\nA: b\rc\r\n\r\n",
    ] {
        let r = ResponseReader::new(Limits::default()).feed(bad.as_bytes());
        assert!(matches!(r, Err(HttpError::Malformed(_))), "{bad:?}");
    }
}

#[test]
fn a_reader_that_failed_ends_with_its_error() {
    let mut r = ResponseReader::new(Limits::default());
    let e = r.feed(b"nonsense\r\n\r\n").expect_err("not a response");
    assert_eq!(r.finish(), Err(e));
}

#[test]
fn switching_protocols_is_a_whole_answer() {
    let mut r = ResponseReader::new(Limits::default());
    let got = r.feed(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n");
    assert_eq!(got.expect("an answer").expect("whole").status, 101);
}

#[test]
fn a_request_is_written_with_the_length_of_its_body_only() {
    let base = || Request::new("POST", "/").header("Host", "a");
    assert!(base().header("Content-Length", "2").body(b"ab".to_vec()).encode().is_ok());
    for (name, value) in [("Content-Length", "3"), ("Transfer-Encoding", "chunked"), ("Host", "b")]
    {
        let r = base().header(name, value).body(b"ab".to_vec()).encode();
        assert!(matches!(r, Err(HttpError::BadRequest(_))), "{name}: {value}");
    }
    let empty = String::from_utf8(base().encode().expect("a request")).expect("text");
    assert!(empty.contains("\r\nContent-Length: 0\r\n"), "RFC 9110, section 8.6: {empty}");
}

#[test]
fn a_request_whose_body_comes_later_says_how_it_goes() {
    let base = || Request::new("POST", "/").header("Host", "a");
    let (chunked, length) = base().encode_streamed().expect("a request");
    let expected = "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked\r\n\r\n";
    assert_eq!((String::from_utf8(chunked).expect("text").as_str(), length), (expected, None));
    let (sized, length) =
        base().header("Content-Length", "3").encode_streamed().expect("a request");
    let expected = "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\n\r\n";
    assert_eq!((String::from_utf8(sized).expect("text").as_str(), length), (expected, Some(3)));
    for (name, value) in [("Content-Length", "x"), ("Transfer-Encoding", "chunked"), ("X", "a\nb")]
    {
        let refused = base().header(name, value).encode_streamed();
        assert!(matches!(refused, Err(HttpError::BadRequest(_))), "{name}: {value}");
    }
    assert_eq!(
        (chunk(b"0123456789"), chunk(b"")),
        (b"a\r\n0123456789\r\n".to_vec(), b"0\r\n\r\n".to_vec())
    );
}

/// The answers of a connection of HTTP/1.1 to `requests`, given by `answer`.
fn answers(requests: &str, answer: impl Fn(&mut Conn, u32)) -> String {
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    let found = c.feed(requests.as_bytes(), 0);
    for i in found {
        if let Incoming::Request { id, .. } = i {
            answer(&mut c, id);
        }
    }
    String::from_utf8(c.take_output()).expect("text")
}

const GET: &str = "GET / HTTP/1.1\r\nHost: a\r\n\r\n";
const HEAD: &str = "HEAD / HTTP/1.1\r\nHost: a\r\n\r\n";

fn field(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

#[test]
fn a_stream_leaves_out_the_fields_that_are_not_valid() {
    let fields = [
        field("X", "a\r\nSet-Cookie: b"),
        field("Y\r\nZ", "c"),
        field("Content-Length", "9"),
        field("W", "d"),
    ];
    let out = answers(GET, |c, id| {
        c.start_stream(id, 200, &fields);
        c.stream(id, b"hi");
        c.end_stream(id);
    });
    assert_eq!(
        out,
        "HTTP/1.1 200 OK\r\nW: d\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nhi\r\n0\r\n\r\n"
    );
}

#[test]
fn the_answer_to_a_head_has_no_body() {
    let whole = Response { status: 200, headers: Vec::new(), body: b"hello".to_vec() };
    let out = answers(HEAD, |c, id| c.respond(id, whole.clone()));
    assert_eq!(out, "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n");
    let sized =
        Response { status: 200, headers: vec![field("Content-Length", "7")], body: Vec::new() };
    assert_eq!(
        answers(HEAD, |c, id| c.respond(id, sized.clone())),
        "HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n"
    );
    let out = answers(HEAD, |c, id| {
        c.start_stream(id, 200, &[]);
        c.stream(id, b"hi");
        c.end_stream(id);
    });
    assert_eq!(out, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
}

#[test]
fn a_status_without_body_streams_none() {
    let out = answers(GET, |c, id| {
        c.start_stream(id, 204, &[]);
        c.stream(id, b"hi");
        c.end_stream(id);
    });
    assert_eq!(out, "HTTP/1.1 204 No Content\r\n\r\n");
}

#[test]
fn a_request_is_answered_once() {
    let two = format!("{GET}{GET}");
    let ok =
        |body: &str| Response { status: 200, headers: Vec::new(), body: body.as_bytes().to_vec() };
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    c.feed(two.as_bytes(), 0);
    c.respond(2, ok("b"));
    c.respond(2, ok("again"));
    c.start_stream(2, 200, &[]);
    c.respond(1, ok("a"));
    let out = String::from_utf8(c.take_output()).expect("text");
    assert_eq!(out.matches("HTTP/1.1 200").count(), 2, "{out}");
}

#[test]
fn a_client_of_http_1_0_gets_no_chunks() {
    let out = answers("GET / HTTP/1.0\r\nConnection: keep-alive\r\n\r\n", |c, id| {
        c.start_stream(id, 200, &[]);
        c.stream(id, b"hi");
        c.end_stream(id);
        assert!(c.is_closed(), "the end of the connection ends the body");
    });
    assert_eq!(out, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nhi");
    let whole = Response { status: 200, headers: Vec::new(), body: Vec::new() };
    let out = answers("GET / HTTP/1.0\r\nConnection: keep-alive\r\n\r\n", |c, id| {
        c.respond(id, whole.clone());
    });
    assert_eq!(out, "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n");
}

#[test]
fn a_client_that_waits_for_100_is_told_to_continue_in_its_turn() {
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    let expecting =
        "POST / HTTP/1.1\r\nHost: a\r\nExpect: 100-Continue\r\nContent-Length: 2\r\n\r\n";
    assert_eq!(c.feed(expecting.as_bytes(), 0), []);
    assert_eq!(c.take_output(), b"HTTP/1.1 100 Continue\r\n\r\n");
    assert_eq!(c.feed(b"a", 0), []);
    assert_eq!(c.take_output(), b"", "once");
    assert_eq!(c.feed(b"b", 0).len(), 1);
    // Behind a request without its answer, the interim one waits.
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    assert_eq!(c.feed(format!("{GET}{expecting}").as_bytes(), 0).len(), 1);
    assert_eq!(c.take_output(), b"");
    c.respond(1, Response { status: 204, headers: Vec::new(), body: Vec::new() });
    assert!(c.can_go_on());
    assert_eq!(c.feed(b"", 0), []);
    let parts = std::iter::repeat_with(|| c.take_output()).take_while(|part| !part.is_empty());
    let out: Vec<u8> = parts.flatten().collect();
    assert!(out.ends_with(b"\r\n\r\nHTTP/1.1 100 Continue\r\n\r\n"), "{out:?}");
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(payload.len()).expect("small").to_be_bytes()[1..].to_vec();
    out.extend_from_slice(&[kind, flags]);
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// A client of HTTP/2 whose settings are sent.
struct Client {
    conn: Connection,
    encoder: Encoder,
}

const POST: [(&str, &str); 3] = [(":method", "POST"), (":scheme", "https"), (":path", "/")];

impl Client {
    fn new() -> Client {
        let mut conn = Connection::new(Settings::default());
        let mut hello = PREFACE.to_vec();
        hello.extend(frame(kind::SETTINGS, 0, 0, &[]));
        assert_eq!(conn.feed(&hello), []);
        conn.take_output();
        Client { conn, encoder: Encoder::new() }
    }

    fn headers(&mut self, stream: u32, fields: &[(&str, &str)], end: bool) -> Vec<Event> {
        let fields: Vec<Field> = fields.iter().map(|(n, v)| Field::new(*n, *v)).collect();
        let block = self.encoder.encode(&fields);
        let flags = flag::END_HEADERS | if end { flag::END_STREAM } else { 0 };
        self.conn.feed(&frame(kind::HEADERS, flags, stream, &block))
    }

    /// The request of a block with `extra` after the pseudo-fields, or `None` when it is malformed.
    fn ask(method: &str, path: &str, extra: &[(&str, &str)]) -> Option<Request> {
        let mut fields = vec![(":method", method), (":scheme", "https"), (":path", path)];
        fields.extend_from_slice(extra);
        match Client::new().headers(1, &fields, true).pop() {
            Some(Event::Request { request, .. }) => Some(request),
            Some(other) => panic!("{other:?}"),
            None => None,
        }
    }
}

#[test]
fn fields_of_http2_follow_the_grammar() {
    let get = |extra: &[(&str, &str)]| Client::ask("GET", "/", extra);
    assert!(get(&[("a", "b c")]).is_some());
    for (name, value) in [
        ("", "v"),
        ("é", "v"),
        ("a:b", "v"),
        ("a b", "v"),
        ("a", " v"),
        ("a", "v\t"),
        ("a", "v\x01"),
        ("content-length", "+0"),
        ("content-length", ""),
        ("host", "a/b"),
    ] {
        assert!(get(&[(name, value)]).is_none(), "{name:?}: {value:?}");
    }
    assert!(Client::ask("G T", "/", &[]).is_none());
    assert!(Client::ask("GET", "/a b", &[]).is_none());
    assert!(Client::ask("GET", "a", &[]).is_none());
    assert!(Client::ask("GET", "*", &[]).is_none());
    assert!(Client::ask("OPTIONS", "*", &[]).is_some());
}

#[test]
fn a_request_of_http2_names_one_host() {
    let get = |extra: &[(&str, &str)]| Client::ask("GET", "/", extra);
    let same = get(&[(":authority", "a"), ("x", "1"), ("host", "A")]).expect("a request");
    assert_eq!(same.headers, [field("host", "a"), field("x", "1")]);
    assert!(get(&[(":authority", "a"), ("host", "b")]).is_none(), "RFC 9113, section 8.3.1");
    assert!(get(&[("host", "a"), ("host", "a")]).is_none());
    assert!(get(&[(":authority", "u@a")]).is_none());
}

#[test]
fn cookies_of_http2_come_joined() {
    let r = Client::ask("GET", "/", &[("cookie", "a=1"), ("x", "1"), ("cookie", "b=2")])
        .expect("a request");
    assert_eq!(
        r.headers,
        [field("cookie", "a=1; b=2"), field("x", "1")],
        "RFC 9113, section 8.2.3"
    );
}

#[test]
fn a_connect_names_only_its_authority() {
    let ask = |fields: &[(&str, &str)]| Client::new().headers(1, fields, true).pop();
    let tunnel = ask(&[(":method", "CONNECT"), (":authority", "a:443")]);
    let Some(Event::Request { request, .. }) = tunnel else {
        panic!("{tunnel:?}");
    };
    assert_eq!((request.method.as_str(), request.target.as_str()), ("CONNECT", "a:443"));
    let path = (":path", "/");
    assert_eq!(ask(&[(":method", "CONNECT"), path, (":authority", "a:443")]), None);
    assert_eq!(ask(&[(":method", "CONNECT")]), None);
}

/// The kind, stream and first four octets of the payload of each frame of `bytes`.
fn frames(mut bytes: &[u8]) -> Vec<(u8, u32, Vec<u8>)> {
    let mut out = Vec::new();
    while let [a, b, c, kind, _, s0, s1, s2, s3, rest @ ..] = bytes {
        let len = usize::from(*a) << 16 | usize::from(*b) << 8 | usize::from(*c);
        out.push((*kind, u32::from_be_bytes([*s0, *s1, *s2, *s3]), rest[..len].to_vec()));
        bytes = &rest[len..];
    }
    out
}

#[test]
fn frames_on_the_way_when_the_server_reset_a_stream_are_ignored() {
    let mut c = Client::new();
    c.headers(1, &POST, false);
    c.conn.feed(&frame(kind::WINDOW_UPDATE, 0, 1, &[0; 4]));
    c.conn.take_output();
    assert_eq!(c.conn.feed(&frame(kind::DATA, 0, 1, b"x")), []);
    let kinds: Vec<u8> = frames(&c.conn.take_output()).iter().map(|f| f.0).collect();
    assert_eq!(kinds, [kind::WINDOW_UPDATE], "only the window of the connection");
    assert_eq!(c.headers(1, &[("x-t", "1")], true), [], "its trailers");
    assert_eq!(c.headers(3, &POST, true).len(), 1, "the connection goes on");
}

#[test]
fn a_request_running_on_a_stream_that_breaks_is_told() {
    let mut c = Client::new();
    c.headers(1, &POST, true);
    let events = c.conn.feed(&frame(kind::WINDOW_UPDATE, 0, 1, &[0; 4]));
    assert_eq!(events, [Event::Reset { stream: 1, code: code::PROTOCOL_ERROR }]);
    c.headers(3, &POST, true);
    let events = c.conn.feed(&frame(kind::DATA, 0, 3, b"x"));
    assert_eq!(events, [Event::Reset { stream: 3, code: code::STREAM_CLOSED }]);
}

#[test]
fn trailers_that_are_malformed_reset_their_stream() {
    for fields in [&[(":path", "/")][..], &[("A", "b")], &[("connection", "close")]] {
        let mut c = Client::new();
        c.headers(1, &POST, false);
        c.conn.take_output();
        assert_eq!(c.headers(1, fields, true), [], "{fields:?}");
        assert_eq!(frames(&c.conn.take_output())[0].0, kind::RST_STREAM, "{fields:?}");
    }
}

/// The fields of the first answer in `out`.
fn answer_fields(out: &[u8]) -> Vec<(String, String)> {
    let block = frames(out).into_iter().find(|f| f.0 == kind::HEADERS).expect("an answer").2;
    let fields = Decoder::new(4096, 1 << 16).decode(&block).expect("a block");
    let text = |b: Vec<u8>| String::from_utf8(b).expect("text");
    fields.into_iter().map(|f| (text(f.name), text(f.value))).collect()
}

#[test]
fn an_answer_of_http2_has_only_valid_fields_and_its_length() {
    let mut c = Client::new();
    c.headers(1, &POST, true);
    let fields = [
        field("X", "a\r\nb"),
        field("b d", "1"),
        field("Connection", "close"),
        field("content-length", "9"),
        field("Y", "2"),
    ];
    c.conn.respond(1, 200, &fields, b"abc").expect("an open stream");
    let got = answer_fields(&c.conn.take_output());
    assert_eq!(got, [field(":status", "200"), field("y", "2"), field("content-length", "3")]);
}

#[test]
fn the_answer_to_a_head_of_http2_has_no_body() {
    let mut c = Client::new();
    c.headers(1, &[(":method", "HEAD"), (":scheme", "https"), (":path", "/")], true);
    c.conn.respond(1, 200, &[], b"abc").expect("an open stream");
    let out = c.conn.take_output();
    assert_eq!(answer_fields(&out), [field(":status", "200"), field("content-length", "3")]);
    assert_eq!(frames(&out).len(), 1);
}

#[test]
fn data_goes_only_after_the_fields_and_the_fields_once() {
    let mut c = Client::new();
    c.headers(1, &POST, true);
    assert!(c.conn.send_data(1, b"x", false).is_err());
    assert!(c.conn.send_headers(1, 200, &[], false).is_ok());
    assert!(c.conn.send_headers(1, 200, &[], false).is_err());
}

#[test]
fn a_client_that_says_goodbye_still_gets_its_answers() {
    let mut c = Client::new();
    c.conn.feed(&frame(kind::GOAWAY, 0, 0, &[0; 8]));
    assert_eq!(c.headers(1, &POST, true).len(), 1);
    // After the goodbye of the server its new streams are ignored, with their data.
    let mut c = Client::new();
    c.conn.go_away();
    c.conn.take_output();
    assert_eq!(c.headers(1, &POST, false), []);
    assert_eq!(c.conn.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"x")), []);
}

#[test]
fn empty_continuations_do_not_go_on_for_ever() {
    let mut c = Client::new();
    c.conn.feed(&frame(kind::HEADERS, 0, 1, &[0x82]));
    let flood = frame(kind::CONTINUATION, 0, 1, &[]).repeat(20_000);
    assert!(matches!(c.conn.feed(&flood).pop(), Some(Event::Failed { .. })));
}

#[test]
fn a_list_past_its_limit_leaves_the_table_in_step() {
    let mut encoder = Encoder::new();
    let long = "v".repeat(100);
    let block = encoder.encode(&[Field::new("a", long.as_str()), Field::new("b", "1")]);
    let again = encoder.encode(&[Field::new("b", "1")]);
    let mut decoder = Decoder::new(4096, 90);
    assert_eq!(decoder.decode(&block), Err(HpackError::ListTooLarge));
    assert_eq!(decoder.decode(&again), Ok(vec![Field::new("b", "1")]));
}

#[test]
fn a_table_that_shrank_and_grew_announces_both_sizes() {
    let mut encoder = Encoder::new();
    let mut decoder = Decoder::new(4096, 4096);
    let first = encoder.encode(&[Field::new("a", "1")]);
    decoder.decode(&first).expect("a block");
    encoder.set_max_table_size(0);
    encoder.set_max_table_size(4096);
    let next = encoder.encode(&[Field::new("a", "1")]);
    assert_eq!(next[0], 0x20, "RFC 7541, section 4.2: the smallest size first");
    assert_eq!(decoder.decode(&next), Ok(vec![Field::new("a", "1")]));
    assert_eq!(decoder.table_size(), 34);
}

#[test]
fn a_carriage_return_does_not_end_a_line_of_data() {
    let e = sse::Event::data("a\rid: 9\r\nb");
    assert_eq!(e.encode(), b"data: a\ndata: id: 9\ndata: b\n\n");
}

#[test]
fn a_message_has_a_number_of_fields() {
    let limits = Limits { max_fields: 2, ..Limits::default() };
    let ask = |fields: &str| {
        let head = format!("GET / HTTP/1.1\r\nHost: a\r\n{fields}\r\n");
        RequestReader::new(limits).feed(head.as_bytes()).map_err(|e| e.status).map(|r| r.is_some())
    };
    assert_eq!(ask("A: 1\r\n"), Ok(true));
    assert_eq!(ask("A: 1\r\nB: 1\r\n"), Err(431));
    let answer = b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 1\r\nC: 1\r\n\r\n";
    assert_eq!(ResponseReader::new(limits).feed(answer), Err(HttpError::TooLarge("fields")));
    let mut conn = Connection::new(Settings { max_fields: 2, ..Settings::default() });
    let mut hello = PREFACE.to_vec();
    hello.extend(frame(kind::SETTINGS, 0, 0, &[]));
    let fields: Vec<Field> = POST
        .iter()
        .chain(&[("a", "1"), ("b", "1"), ("c", "1")])
        .map(|(n, v)| Field::new(*n, *v))
        .collect();
    let block = Encoder::new().encode(&fields);
    hello.extend(frame(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, 1, &block));
    assert_eq!(conn.feed(&hello), [Event::Refused { stream: 1, status: 431 }]);
}

#[test]
fn requests_that_wait_for_their_answer_have_a_limit() {
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    let found = c.feed(GET.repeat(MAX_PIPELINED + 2).as_bytes(), 1);
    assert_eq!(found.len(), MAX_PIPELINED);
    assert!(!c.wants_read());
    assert_eq!(c.deadline_ms(), 1 + IDLE_TIMEOUT_MS, "the client is not late");
    assert_eq!(c.feed(b"", 2), []);
    let ok = Response { status: 204, headers: Vec::new(), body: Vec::new() };
    c.respond(1, ok.clone());
    c.respond(2, ok);
    assert!(c.wants_read());
    assert_eq!(c.feed(b"", 3).len(), 2);
}

#[test]
fn the_time_for_the_fields_does_not_cut_a_body() {
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    c.feed(b"P", 1);
    assert_eq!(c.deadline_ms(), 1 + HEADER_TIMEOUT_MS);
    c.feed(b"OST / HTTP/1.1\r\nHost: a\r\nContent-Length: 9\r\n\r\n12", 2);
    assert_eq!(c.deadline_ms(), 2 + IDLE_TIMEOUT_MS);
    // A list of fields of HTTP/2 without its end counts as fields that are arriving.
    let mut c = Conn::new(None, ConnSettings::default(), 0);
    let mut hello = PREFACE.to_vec();
    hello.extend(frame(kind::SETTINGS, 0, 0, &[]));
    c.feed(&hello, 1);
    assert_eq!(c.deadline_ms(), 1 + IDLE_TIMEOUT_MS);
    c.feed(&frame(kind::HEADERS, 0, 1, &[0x82]), 2);
    c.feed(&frame(kind::CONTINUATION, 0, 1, &[0x82]), 3);
    assert_eq!(c.deadline_ms(), 2 + HEADER_TIMEOUT_MS);
}

#[test]
fn a_client_of_http2_that_waits_for_100_is_told_to_continue() {
    let mut c = Client::new();
    let mut fields = POST.to_vec();
    fields.push(("expect", "100-continue"));
    assert_eq!(c.headers(1, &fields, false), []);
    assert_eq!(answer_fields(&c.conn.take_output()), [field(":status", "100")]);
    assert_eq!(c.conn.feed(&frame(kind::DATA, flag::END_STREAM, 1, b"x")).len(), 1);
}

#[test]
fn what_follows_an_answer_is_kept() {
    let mut r = ResponseReader::new(Limits::default());
    r.feed(b"HTTP/1.1 101 Switching Protocols\r\n\r\nraw").expect("an answer").expect("whole");
    assert_eq!(r.rest(), b"raw");
    assert_eq!(r.feed(b"x"), Err(HttpError::Truncated), "one reader reads one answer");
}

#[test]
fn a_stream_that_depends_on_itself_is_an_error() {
    let mut c = Client::new();
    c.headers(1, &POST, true);
    let events = c.conn.feed(&frame(kind::PRIORITY, 0, 1, &[0, 0, 0, 1, 7]));
    assert_eq!(events, [Event::Reset { stream: 1, code: code::PROTOCOL_ERROR }]);
    // An idle stream cannot be reset, so the connection ends.
    let events = c.conn.feed(&frame(kind::PRIORITY, 0, 3, &[0x80, 0, 0, 3, 7]));
    assert_eq!(events, [Event::Failed { code: code::PROTOCOL_ERROR }]);
}
