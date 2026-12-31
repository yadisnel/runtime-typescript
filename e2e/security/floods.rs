//! The ways to abuse HTTP/2 that are known, each from a client of its own against a server that runs: the server ends
//! that client as its limits say and counts it, and the only core goes on answering another client meanwhile.

#![cfg(target_os = "linux")]

use std::io::{Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;
use rt_http_proto::hpack::Decoder;
use rt_http_proto::http2::PREFACE;
use rt_http_proto::http2_frames::{code, flag, kind, setting};

const PATIENCE: Duration = Duration::from_secs(10);
/// The longest that an answer to the other client may take.
const LATE: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(2);
/// `limits.idle_timeout` of the program, which is the time that an answer waits for its client.
const IDLE: &str = "idle_timeout = \"1s\"\n";
const FRAME_HEADER: usize = 9;
/// The bytes of the table of HPACK, and the most that a list of fields may have.
const TABLE: usize = 4 << 10;
const FIELDS: usize = 64 << 10;
/// The place of the last field that went to the table, and how many times it makes a list of 80 KB.
const ENTRY: u8 = 0xbe;
const PAST: usize = 20;
/// `GET /page` of `localhost`, by the static table (RFC 7541, appendix A).
const GET: &[u8] = b"\x82\x86\x04\x05/page\x01\x09localhost";

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("a short payload").to_be_bytes();
    [&length[1..], &[kind, flags], &stream.to_be_bytes(), payload].concat()
}

/// A request without a body.
fn request(stream: u32, fields: &[u8]) -> Vec<u8> {
    frame(kind::HEADERS, flag::END_HEADERS | flag::END_STREAM, stream, fields)
}

/// The numbers of `count` streams of a client.
fn streams(count: u32) -> impl Iterator<Item = u32> {
    (0..count).map(|at| 2 * at + 1)
}

/// `GET /page` with a field that fills the table, and `count` times its place in it.
fn bomb(count: usize) -> Vec<u8> {
    const VALUE: usize = 4_000;
    // A new name of one byte, which the table keeps, and the length of the value with a prefix of 7 bits.
    let left = VALUE - 0x7f;
    let low = u8::try_from(left % 128).expect("7 bits") | 0x80;
    let high = u8::try_from(left / 128).expect("7 bits");
    [GET, &[0x40, 1, b'x', 0x7f, low, high], &[b'y'; VALUE], &vec![ENTRY; count]].concat()
}

/// A pattern: its kind in the metrics, the error that ends the connection and what the client sends.
struct Flood {
    kind: &'static str,
    error: u32,
    sent: Vec<u8>,
}

/// Each one sends at least twice what a client may in a second.
fn floods() -> Vec<Flood> {
    let calm = |kind, sent| Flood { kind, error: code::ENHANCE_YOUR_CALM, sent };
    let reset =
        |stream| [request(stream, GET), frame(kind::RST_STREAM, 0, stream, &code::CANCEL.to_be_bytes())].concat();
    let again = |stream| request(stream, &[GET, &[ENTRY; PAST]].concat());
    let continued = |piece: &[u8], count| {
        [frame(kind::HEADERS, 0, 1, &GET[..1]), frame(kind::CONTINUATION, 0, 1, piece).repeat(count)].concat()
    };
    vec![
        calm("resets", streams(200).flat_map(reset).collect()),
        // Requests without a path, which make the server reset their streams.
        calm("resets", streams(200).flat_map(|stream| request(stream, &GET[..1])).collect()),
        calm("continuations", continued(&[0; 1_000], 260)),
        calm("continuations", continued(&[], 30_000)),
        calm("pings", frame(kind::PING, 0, 0, &[0; 8]).repeat(30)),
        calm("settings", frame(kind::SETTINGS, 0, 0, &[]).repeat(30)),
        calm("window_updates", frame(kind::WINDOW_UPDATE, 0, 0, &1_u32.to_be_bytes()).repeat(2_500)),
        calm("others", frame(kind::PRIORITY_UPDATE, 0, 0, &1_u32.to_be_bytes()).repeat(250)),
        // It asks for a table of 65,536 bytes.
        Flood { kind: "fields", error: code::COMPRESSION_ERROR, sent: request(1, b"\x3f\xe1\xff\x03") },
        // 4 MB of fields in 5 KB.
        calm("fields", request(1, &bomb(1_000))),
        // Each of these gets its 431 until they are too many.
        calm("fields", [request(1, &bomb(PAST)), streams(200).skip(1).flat_map(again).collect()].concat()),
    ]
}

/// A frame of the server.
#[derive(Debug)]
struct Frame {
    kind: u8,
    stream: u32,
    payload: Vec<u8>,
}

impl Frame {
    /// The error that the frame has at the byte `at`.
    fn error(&self, at: usize) -> u32 {
        u32::from_be_bytes(self.payload[at..at + 4].try_into().expect("four bytes"))
    }
}

/// A connection that says `settings` first.
fn connected(address: SocketAddr, settings: &[u8]) -> TcpStream {
    let mut stream = TcpStream::connect(address).expect("a connection");
    stream.set_read_timeout(Some(PATIENCE)).expect("a time");
    stream.write_all(&[PREFACE, &frame(kind::SETTINGS, 0, 0, settings)].concat()).expect("the start goes");
    stream
}

/// The frames that come until the server closes.
fn rest(mut stream: TcpStream) -> Vec<Frame> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).expect("the server closes");
    let mut frames = Vec::new();
    let mut left = &bytes[..];
    while let Some((head, after)) = left.split_at_checked(FRAME_HEADER) {
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
        let stream = u32::from_be_bytes([head[5], head[6], head[7], head[8]]);
        frames.push(Frame { kind: head[3], stream, payload: after[..length].to_vec() });
        left = &after[length..];
    }
    frames
}

/// How many abuses of `kind` the server has counted.
fn counted(address: SocketAddr, kind: &str) -> usize {
    let text = Client::connect(address).get("/_rt/metrics").body;
    let start = format!("rt_http2_abuse_total{{kind=\"{kind}\"}} ");
    let count = text.lines().find_map(|line| line.strip_prefix(&start)).expect("the metric");
    count.parse().expect("a number")
}

/// Sends each flood, and looks at the end of its connection.
fn send_all(address: SocketAddr) {
    for (at, Flood { kind, error, sent }) in floods().into_iter().enumerate() {
        let before = counted(address, kind);
        let mut stream = connected(address, &[]);
        stream.write_all(&sent).expect("the frames go");
        let frames = rest(stream);
        let away = frames.iter().rfind(|frame| frame.kind == kind::GOAWAY).expect("a GOAWAY");
        assert_eq!(away.error(4), error, "{at}, {kind}: {frames:?}");
        assert_eq!(counted(address, kind), before + 1, "{at}, {kind}");
    }
}

/// A client that asks for a page and gives no window for it loses its stream.
fn stall(address: SocketAddr) {
    let no_window = [&setting::INITIAL_WINDOW_SIZE.to_be_bytes()[..], &0_u32.to_be_bytes()].concat();
    let mut stream = connected(address, &no_window);
    stream.write_all(&request(1, GET)).expect("the request goes");
    let frames = rest(stream);
    let reset = frames.iter().find(|frame| frame.kind == kind::RST_STREAM).expect("a reset");
    assert_eq!((reset.stream, reset.error(0)), (1, code::CANCEL), "{frames:?}");
    assert_eq!(counted(address, "stalls"), 1);
}

/// A list of fields past its limit gets a 431, and its connection goes on.
fn a_large_list(address: SocketAddr) {
    let before = counted(address, "fields");
    let mut stream = connected(address, &[]);
    stream.write_all(&[request(1, &bomb(PAST)), request(3, GET)].concat()).expect("the requests go");
    stream.shutdown(Shutdown::Write).expect("the client ends");
    let frames = rest(stream);
    let mut decoder = Decoder::new(TABLE, FIELDS);
    let mut status = |stream: u32| {
        let answer = frames.iter().find(|frame| frame.kind == kind::HEADERS && frame.stream == stream);
        let fields = decoder.decode(&answer.expect("an answer").payload).expect("the fields of the answer");
        String::from_utf8(fields[0].value.clone()).expect("a status")
    };
    assert_eq!([status(1), status(3)], ["431", "200"], "{frames:?}");
    assert_eq!(counted(address, "fields"), before);
}

/// Asks for a page again and again until `is_over`, and gives how many answers came.
fn ask(address: SocketAddr, is_over: &AtomicBool) -> usize {
    let mut client = Client::connect(address);
    let mut count = 0;
    while !is_over.load(Ordering::Relaxed) {
        let begin = Instant::now();
        assert_eq!(client.get("/page").status, 200);
        assert!(begin.elapsed() < LATE, "an answer took {:?}", begin.elapsed());
        count += 1;
        thread::sleep(PAUSE);
    }
    count
}

#[test]
fn each_abuse_of_http2_ends_its_client_and_the_others_have_their_answers() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program_set("attacked", &folder.join("floods"), IDLE);
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let address = server.address;
    let is_over = AtomicBool::new(false);
    thread::scope(|scope| {
        let other = scope.spawn(|| ask(address, &is_over));
        let abuses = scope.spawn(|| {
            send_all(address);
            stall(address);
            a_large_list(address);
        });
        let ended = abuses.join();
        is_over.store(true, Ordering::Relaxed);
        assert!(other.join().expect("the other client has its answers") > 0);
        ended.expect("each abuse ends as it has to");
    });
    assert_eq!(server.stop().code, Some(0));
}
