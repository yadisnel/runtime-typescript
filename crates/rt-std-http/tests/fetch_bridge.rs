//! The server over real sockets (014 FR-001, FR-002, FR-005) with a program written in Rust: the answers of a
//! connection that stays open, those of requests that come together, the ones that no program sees, a program that fails,
//! the arena of each request, HTTP/2 (033 FR-004, FR-015) and the clients that are late. The program runs itself again as the server (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::future::poll_fn;
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use rt_abi::request_entry::{Failure, Received, Reply, end, read, rt_request_taken};
use rt_gc::Arena;
use rt_gc::object::kind;
use rt_http_proto::hpack::{Encoder, Field};
use rt_http_proto::http2::{FRAME_HEADER, PREFACE, code, flag, kind as frames, setting};
use rt_http_proto::limits::Timeouts;
use rt_http_proto::server::Settings;
use rt_runtime::Alarm;
use rt_std_http::fetch_bridge::{Limits, Options, serve};
use rt_std_http::routing::Routing;
use rt_std_http::security::Security;
use rt_std_http::sender::Proxies;

const PORT_VARIABLE: &str = "RT_FETCH_BRIDGE_PORT";
const START: Duration = Duration::from_secs(20);
/// The times of the connections.
const TIMEOUTS: Timeouts = Timeouts { header_ms: 300, idle_ms: 1_000 };
/// How long the program takes to answer `/slow`: more than an idle connection lasts.
const SLOW: Duration = Duration::from_millis(1_500);
/// The time that the program has to answer a request.
const REQUEST: Duration = Duration::from_millis(2_500);
/// How long the program takes to answer `/late`.
const LATE: Duration = Duration::from_millis(3_500);
/// The body of `/large`, which no socket keeps whole.
const LARGE: usize = 64 << 20;
/// The limit of the body of a request (D-035).
const BODY_LIMIT: usize = 1 << 20;

/// The program: it answers with the method, the path and the body.
fn fetch() {
    let id = rt_request_taken();
    let received = read(id, Received::clone);
    if received.url.ends_with("/fail") {
        return end(id, Err(Failure::of_program("Error: no".to_owned())));
    }
    for (path, time) in [("/slow", SLOW), ("/late", LATE)] {
        if received.url.ends_with(path) {
            return rt_runtime::spawn(async move {
                let mut alarm = Alarm::default();
                alarm.set(time);
                poll_fn(|context| alarm.poll_rung(context)).await;
                end(id, Ok(Reply { status: 200, body: b"slow".to_vec(), ..Reply::default() }));
            });
        }
    }
    if received.url.ends_with("/client") {
        let body = format!("{} {}", received.address, received.url).into_bytes();
        return end(id, Ok(Reply { status: 200, body, ..Reply::default() }));
    }
    if received.url.ends_with("/large") {
        return end(id, Ok(Reply { status: 200, body: vec![b'x'; LARGE], ..Reply::default() }));
    }
    let is_in_arena = Arena::contains(Arena::alloc(kind::RAW, 64).as_ptr());
    let body = String::from_utf8(received.body).expect("a text");
    let body = format!("{} {} {body:?} {is_in_arena}", received.method, received.url).into_bytes();
    let headers = vec![("x-a".to_owned(), "1".to_owned())];
    end(id, Ok(Reply { status: 201, reason: "Made".to_owned(), headers, body }));
}

fn run_server(port: u16) -> i32 {
    rt_runtime::use_collector();
    let runtime = rt_runtime::Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("the runtime");
    runtime.run(move |_| async move {
        let connections = Settings { timeouts: TIMEOUTS, ..Settings::default() };
        let request_ms = u64::try_from(REQUEST.as_millis()).expect("a short time");
        let options = Options {
            handler: fetch,
            protocol: None,
            limits: Limits { connections, request_ms },
            shows_errors: false,
            routing: Routing::default(),
            proxies: Proxies::read("127.0.0.0/8"),
            security: Security::default(),
        };
        match serve(SocketAddr::from(([127, 0, 0, 1], port)), options).await {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("serve: {error}");
                1
            }
        }
    })
}

struct Server(Child, u16);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start() -> Server {
    let free = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = free.local_addr().expect("its address").port();
    drop(free);
    let program = std::env::current_exe().expect("the test program");
    let child = Command::new(program).env(PORT_VARIABLE, port.to_string()).spawn().expect("the server");
    let server = Server(child, port);
    let begin = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(begin.elapsed() < START, "the server does not listen");
        std::thread::sleep(Duration::from_millis(20));
    }
    server
}

/// The status line, the headers and the body of the next answer.
fn answer(reader: &mut BufReader<TcpStream>) -> (String, Vec<String>, String) {
    let mut line = || {
        let mut line = String::new();
        reader.read_line(&mut line).expect("a line");
        line.trim_end().to_owned()
    };
    let status = line();
    let headers: Vec<String> = std::iter::from_fn(|| Some(line()).filter(|line| !line.is_empty())).collect();
    let length = headers.iter().find_map(|header| header.strip_prefix("Content-Length: ")).expect("a length");
    let mut body = vec![0; length.parse().expect("a number")];
    reader.read_exact(&mut body).expect("the body");
    (status, headers, String::from_utf8(body).expect("a text"))
}

fn connect(server: &Server) -> BufReader<TcpStream> {
    let stream = TcpStream::connect(("127.0.0.1", server.1)).expect("a connection");
    stream.set_read_timeout(Some(START)).expect("a limit");
    BufReader::new(stream)
}

fn send(connection: &mut BufReader<TcpStream>, bytes: &[u8]) {
    connection.get_mut().write_all(bytes).expect("the request");
}

fn requests_of_one_connection(server: &Server) {
    let mut connection = connect(server);
    for _ in 0..3 {
        send(&mut connection, b"POST /a?b HTTP/1.1\r\nHost: a.test\r\nContent-Length: 2\r\n\r\nhi");
        let (status, headers, body) = answer(&mut connection);
        assert_eq!(status, "HTTP/1.1 201 Made");
        assert!(headers.contains(&"x-a: 1".to_owned()), "{headers:?}");
        assert_eq!(body, "POST http://a.test/a?b \"hi\" true");
    }
}

fn the_client_of_a_request(server: &Server) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /client HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "127.0.0.1 http://a/client");
    let behind = "X-Forwarded-For: 192.0.2.1\r\nX-Forwarded-Proto: https\r\n";
    send(&mut connection, format!("GET /client HTTP/1.1\r\nHost: a\r\n{behind}\r\n").as_bytes());
    let (_, headers, body) = answer(&mut connection);
    assert_eq!(body, "192.0.2.1 https://a/client");
    assert!(headers.contains(&"strict-transport-security: max-age=31536000".to_owned()), "{headers:?}");
}

/// Also the answers that no program sees are protected (033 FR-010).
fn the_headers_that_protect(server: &Server) {
    let mut connection = connect(server);
    for target in ["/client", "/fail"] {
        send(&mut connection, format!("GET {target} HTTP/1.1\r\nHost: a\r\n\r\n").as_bytes());
        let (_, headers, _) = answer(&mut connection);
        for expected in ["x-content-type-options: nosniff", "x-frame-options: SAMEORIGIN"] {
            assert!(headers.iter().any(|header| header == expected), "{target}: {headers:?}");
        }
        assert!(headers.iter().any(|header| header.starts_with("content-security-policy: default-src 'self'")));
        assert!(!headers.iter().any(|header| header.starts_with("strict-transport-security")), "it is no TLS");
    }
}

fn requests_that_come_together(server: &Server) {
    // More than wait at once.
    const TOGETHER: usize = 250;
    let mut connection = connect(server);
    let all: Vec<String> = (0..TOGETHER).map(|n| format!("GET /{n} HTTP/1.1\r\nHost: a\r\n\r\n")).collect();
    send(&mut connection, all.concat().as_bytes());
    for n in 0..TOGETHER {
        assert_eq!(answer(&mut connection).2, format!("GET http://a/{n} \"\" true"));
    }
}

fn requests_without_program(server: &Server) {
    let large = format!("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: {}\r\n\r\n", BODY_LIMIT + 1);
    for (request, status) in [
        ("TRACE / HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 501 Not Implemented"),
        ("GET http://u:p@a/ HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 400 Bad Request"),
        (large.as_str(), "HTTP/1.1 413 Content Too Large"),
    ] {
        let mut connection = connect(server);
        send(&mut connection, request.as_bytes());
        assert_eq!(answer(&mut connection).0, status);
    }
}

fn a_program_that_fails(server: &Server) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /fail HTTP/1.1\r\nHost: a\r\n\r\n");
    let (status, _, body) = answer(&mut connection);
    assert_eq!(status, "HTTP/1.1 500 Internal Server Error");
    assert!(!body.contains("Error: no"), "{body}");
    send(&mut connection, b"GET /next HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "GET http://a/next \"\" true");
    assert_eq!(connection.read(&mut [0]).expect("the end"), 0);
}

fn a_client_that_leaves(server: &Server) {
    for _ in 0..50 {
        let mut connection = connect(server);
        send(&mut connection, b"GET / HTTP/1.1\r\nHost: a\r\n\r\nGET /b HT");
    }
    requests_of_one_connection(server);
}

fn a_program_slower_than_an_idle_connection(server: &Server) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /slow HTTP/1.1\r\nHost: a\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "slow");
    assert_eq!(answer(&mut connection).2, "GET http://a/b \"\" true");
}

fn a_program_that_is_late(server: &Server) {
    let mut connection = connect(server);
    let begin = Instant::now();
    send(&mut connection, b"GET /late HTTP/1.1\r\nHost: a\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 504 Gateway Timeout");
    assert!((REQUEST / 2..LATE).contains(&begin.elapsed()), "{:?}", begin.elapsed());
    // The connection goes on, and what the program answers later is of nobody.
    assert_eq!(answer(&mut connection).2, "GET http://a/b \"\" true");
    std::thread::sleep(Duration::from_millis(TIMEOUTS.idle_ms / 2));
    send(&mut connection, b"GET /c HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "GET http://a/c \"\" true");
}

/// How long the server keeps `connection`, whose client sends nothing more.
fn time_to_the_end(connection: &mut impl Read) -> Duration {
    let begin = Instant::now();
    // A reset is an end too.
    while matches!(connection.read(&mut [0; 4096]), Ok(1..)) {}
    begin.elapsed()
}

fn clients_that_are_late(server: &Server) {
    for (sent, limit_ms) in [(&b"GET / HTTP/1.1\r\nHo"[..], TIMEOUTS.header_ms), (b"", TIMEOUTS.idle_ms)] {
        let mut connection = connect(server);
        send(&mut connection, sent);
        let time = time_to_the_end(&mut connection);
        let limit = Duration::from_millis(limit_ms);
        assert!((limit / 2..limit * 5).contains(&time), "{time:?} for {sent:?}");
    }
    // One that does not read the answer: the server gives it up before it has written all of it.
    let mut connection = connect(server);
    send(&mut connection, b"GET /large HTTP/1.1\r\nHost: a\r\n\r\n");
    std::thread::sleep(Duration::from_millis(TIMEOUTS.idle_ms * 3));
    let mut all = Vec::new();
    let _ = connection.read_to_end(&mut all);
    assert!(all.len() < LARGE, "{}", all.len());
    // One that reads gets it whole.
    let mut connection = connect(server);
    send(&mut connection, b"GET /large HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2.len(), LARGE);
}

fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).expect("a short frame").to_be_bytes();
    [&length[1..], &[kind, flags], &stream.to_be_bytes(), payload].concat()
}

/// The kind, the flags, the stream and the payload of the next frame.
fn next_frame(connection: &mut BufReader<TcpStream>) -> (u8, u8, u32, Vec<u8>) {
    let mut head = [0; FRAME_HEADER];
    connection.read_exact(&mut head).expect("a frame");
    let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
    let mut payload = vec![0; usize::try_from(length).expect("a length")];
    connection.read_exact(&mut payload).expect("its payload");
    (head[3], head[4], u32::from_be_bytes([head[5], head[6], head[7], head[8]]), payload)
}

/// A connection of HTTP/2 whose streams have a window of `window` bytes.
fn connect_http2(server: &Server, window: u32) -> (BufReader<TcpStream>, Encoder) {
    let mut connection = connect(server);
    let settings = [&setting::INITIAL_WINDOW_SIZE.to_be_bytes()[..], &window.to_be_bytes()].concat();
    send(&mut connection, &[PREFACE, &frame(frames::SETTINGS, 0, 0, &settings)].concat());
    (connection, Encoder::new())
}

fn get(encoder: &mut Encoder, stream: u32, path: &str) -> Vec<u8> {
    let fields = [(":method", "GET"), (":scheme", "http"), (":authority", "a"), (":path", path)];
    let block = encoder.encode(&fields.map(|(name, value)| Field::new(name, value)));
    frame(frames::HEADERS, flag::END_HEADERS | flag::END_STREAM, stream, &block)
}

fn requests_of_http2(server: &Server) {
    let (mut connection, mut encoder) = connect_http2(server, 65_535);
    let slow = get(&mut encoder, 1, "/slow");
    send(&mut connection, &slow);
    // The next one comes while the first one runs, and its answer goes first.
    std::thread::sleep(Duration::from_millis(100));
    let fast = get(&mut encoder, 3, "/fast");
    send(&mut connection, &fast);
    let mut bodies = Vec::new();
    while bodies.len() < 2 {
        let (kind, flags, stream, payload) = next_frame(&mut connection);
        if kind == frames::DATA {
            assert_eq!(flags, flag::END_STREAM);
            bodies.push((stream, String::from_utf8(payload).expect("a text")));
        }
    }
    assert_eq!(bodies, [(3, "GET http://a/fast \"\" true".to_owned()), (1, "slow".to_owned())]);
    // A client that leaves a request gets the answers of the others.
    let requests = [get(&mut encoder, 5, "/slow"), get(&mut encoder, 7, "/after")];
    send(
        &mut connection,
        &[&requests[0][..], &frame(frames::RST_STREAM, 0, 5, &code::CANCEL.to_be_bytes()), &requests[1]].concat(),
    );
    let answered = std::iter::repeat_with(|| next_frame(&mut connection)).find(|found| found.0 == frames::DATA);
    assert_eq!(answered.map(|found| found.2), Some(7));
}

fn clients_of_http2_that_abuse(server: &Server) {
    let (mut connection, _) = connect_http2(server, 65_535);
    send(&mut connection, &frame(frames::PING, 0, 0, &[0; 8]).repeat(50));
    let away = std::iter::repeat_with(|| next_frame(&mut connection)).find(|found| found.0 == frames::GOAWAY);
    assert_eq!(away.expect("a GOAWAY").3[4..], code::ENHANCE_YOUR_CALM.to_be_bytes());
    time_to_the_end(&mut connection);
    // One that never opens the window of an answer: its stream ends.
    let (mut connection, mut encoder) = connect_http2(server, 0);
    let request = get(&mut encoder, 1, "/a");
    send(&mut connection, &request);
    let reset = std::iter::repeat_with(|| next_frame(&mut connection)).find(|found| found.0 == frames::RST_STREAM);
    assert_eq!(reset.map(|found| (found.2, found.3)), Some((1, code::CANCEL.to_be_bytes().to_vec())));
    requests_of_one_connection(server);
}

pub fn main() {
    if let Some(port) = std::env::var(PORT_VARIABLE).ok().and_then(|port| port.parse().ok()) {
        std::process::exit(run_server(port));
    }
    let server = start();
    requests_of_one_connection(&server);
    the_client_of_a_request(&server);
    the_headers_that_protect(&server);
    requests_that_come_together(&server);
    requests_without_program(&server);
    a_program_that_fails(&server);
    a_client_that_leaves(&server);
    a_program_slower_than_an_idle_connection(&server);
    a_program_that_is_late(&server);
    clients_that_are_late(&server);
    requests_of_http2(&server);
    clients_of_http2_that_abuse(&server);
    println!("the server answers over sockets: ok");
}
