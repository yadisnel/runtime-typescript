//! The server over real sockets (014 FR-001, FR-002, FR-005) with a program written in Rust: the answers of a
//! connection that stays open, those of requests that come together, the ones that no program sees, a program that fails,
//! the arena of each request, HTTP/2 (033 FR-004, FR-015) and the clients that are late. The program runs itself again as the server (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::future::poll_fn;
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rt_abi::calls::Asked;
use rt_abi::request_entry::{Failure, Received, Reply, end, hold, left, read, release, rt_request_taken, set_limit};
use rt_gc::Arena;
use rt_gc::object::kind;
use rt_http_proto::hpack::{Encoder, Field};
use rt_http_proto::http2::{FRAME_HEADER, PREFACE, code, flag, kind as frames, setting};
use rt_http_proto::limits::Timeouts;
use rt_http_proto::server::Settings;
use rt_runtime::Alarm;
use rt_std_http::assets::ServedAssets;
use rt_std_http::fetch_bridge::{Limits, Options, serve};
use rt_std_http::request::wait;
use rt_std_http::routing::Routing;
use rt_std_http::security::Security;
use rt_std_http::sender::Proxies;
use rtc_assets::output::Output;
use rtc_assets::section::{Embed, beside, section};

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

/// The time of a request whose program gives it one.
const SHORT: Duration = Duration::from_millis(400);

/// What the program noted, which `/notes` gives.
static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn note(text: String) {
    NOTES.lock().unwrap_or_else(PoisonError::into_inner).push(text);
}

/// Answers the request `id` with `body`.
fn say(id: i64, body: &[u8]) {
    end(id, Ok(Reply { status: 200, body: body.to_vec(), ..Reply::default() }));
}

/// Notes why nobody waits for the request `id`, when that happens.
fn note_left(id: i64, name: &'static str) {
    rt_runtime::spawn(async move {
        if let Some(left) = left(id).await {
            note(format!("{name} {left:?}"));
        }
    });
}

/// The requests with something more than an answer; whether `path` is one of them.
fn fetch_with_life(id: i64, path: &str) -> bool {
    match path {
        "/work" => {
            hold(id);
            note_left(id, "work");
            say(id, b"before the work");
            rt_runtime::spawn(async move {
                let mut alarm = Alarm::default();
                alarm.set(SHORT);
                poll_fn(|context| alarm.poll_rung(context)).await;
                note(format!("worked {}", read(id, |received| !received.url.is_empty())));
                release(id);
            });
        }
        "/long-work" => {
            set_limit(id, u64::try_from(SHORT.as_millis()).expect("a short time"));
            hold(id);
            note_left(id, "long-work");
            say(id, b"before the work");
        }
        "/quick" => {
            set_limit(id, u64::try_from(SHORT.as_millis()).expect("a short time"));
            note_left(id, "quick");
        }
        "/left" => note_left(id, "left"),
        "/notes" => {
            let notes = std::mem::take(&mut *NOTES.lock().unwrap_or_else(PoisonError::into_inner));
            say(id, notes.join(", ").as_bytes());
        }
        _ => return false,
    }
    true
}

/// Answers the request `id` with the film, as `ctx.file` does.
async fn say_film(id: i64) {
    const FILE: i64 = 6;
    let path = folder(std::process::id()).join("b.22222222.png");
    let path = path.to_str().expect("a text").to_owned();
    let opened = wait(Asked { operation: FILE, numbers: vec![id], texts: vec![path], ..Asked::default() });
    let opened = opened.await.unwrap_or_else(|failed| panic!("the film does not open: {:?}", failed.texts));
    let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let headers = vec![
        pair("etag", &opened.texts[0]),
        pair("last-modified", &opened.texts[1]),
        pair("content-type", &opened.texts[2]),
        pair(":file", &opened.numbers[0].to_string()),
    ];
    end(id, Ok(Reply { status: 200, headers, ..Reply::default() }));
}

/// The program: it answers with the method, the path and the body.
fn fetch() {
    let id = rt_request_taken();
    let received = read(id, Received::clone);
    if fetch_with_life(id, received.url.trim_start_matches("http://a")) {
        return;
    }
    if received.url.ends_with("/film") {
        return rt_runtime::spawn(say_film(id));
    }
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

/// The bytes of the asset that is in a file: more than a socket or a window takes at once.
fn film() -> Vec<u8> {
    (0..5_000_003_u32).map(|at| (at % 251).to_le_bytes()[0]).collect()
}

/// The asset of the executable, and the one of a file.
fn outputs() -> [Output; 2] {
    [Output::named("a.11111111.png".to_owned(), b"small".to_vec()), Output::named("b.22222222.png".to_owned(), film())]
}

const EMBED: Embed = Embed::UpTo(100);

/// Where the server with the process `id` has its file.
fn folder(id: u32) -> PathBuf {
    std::env::temp_dir().join(format!("rt-fetch-bridge-{id}"))
}

fn write_files() {
    let folder = folder(std::process::id());
    std::fs::create_dir_all(&folder).expect("the folder");
    for (name, bytes) in beside(&outputs(), EMBED) {
        std::fs::write(folder.join(name), bytes).expect("the file");
    }
}

fn assets() -> ServedAssets {
    ServedAssets::new(section(&outputs(), EMBED).expect("it fits").leak(), folder(std::process::id()))
}

fn run_server(port: u16) -> i32 {
    rt_runtime::use_collector();
    write_files();
    let runtime = rt_runtime::Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("the runtime");
    runtime.run(move |_| async move {
        let connections = Settings { timeouts: TIMEOUTS, ..Settings::default() };
        let request_ms = u64::try_from(REQUEST.as_millis()).expect("a short time");
        let options = Options {
            handler: fetch,
            protocol: None,
            limits: Limits { connections, request_ms },
            shows_errors: false,
            assets: assets(),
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
        let _ = std::fs::remove_dir_all(folder(self.0.id()));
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
    let (status, headers, body) = answer_bytes(reader);
    (status, headers, String::from_utf8(body).expect("a text"))
}

fn answer_bytes(reader: &mut BufReader<TcpStream>) -> (String, Vec<String>, Vec<u8>) {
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
    (status, headers, body)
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

/// What the program has noted since the last time.
fn notes(server: &Server) -> String {
    let mut connection = connect(server);
    send(&mut connection, b"GET /notes HTTP/1.1\r\nHost: a\r\n\r\n");
    answer(&mut connection).2
}

fn a_work_after_the_answer(server: &Server) {
    let mut connection = connect(server);
    let begin = Instant::now();
    send(&mut connection, b"GET /work HTTP/1.1\r\nHost: a\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "before the work");
    assert_eq!(answer(&mut connection).2, "GET http://a/b \"\" true");
    assert!(begin.elapsed() < SHORT, "the answers wait for the work: {:?}", begin.elapsed());
    // The client that has its answer may leave: the work goes on.
    drop(connection);
    std::thread::sleep(SHORT * 2);
    assert_eq!(notes(server), "worked true", "the request was there, and nobody left it");
    let mut connection = connect(server);
    send(&mut connection, b"GET /long-work HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).2, "before the work");
    assert_eq!(notes(server), "");
    std::thread::sleep(SHORT * 2);
    assert_eq!(notes(server), "long-work Time");
}

fn a_request_with_a_time_of_its_own(server: &Server) {
    let mut connection = connect(server);
    let begin = Instant::now();
    send(&mut connection, b"GET /quick HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 504 Gateway Timeout");
    assert!((SHORT / 2..REQUEST / 2).contains(&begin.elapsed()), "{:?}", begin.elapsed());
    assert_eq!(notes(server), "quick Time");
}

fn a_client_that_leaves_before_its_answer(server: &Server) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /left HTTP/1.1\r\nHost: a\r\n\r\n");
    std::thread::sleep(SHORT / 4);
    assert_eq!(notes(server), "");
    drop(connection);
    std::thread::sleep(SHORT / 4);
    assert_eq!(notes(server), "left Client");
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

fn assets_of_the_executable_and_of_a_file(server: &Server) {
    let film = film();
    let mut connection = connect(server);
    let one = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: a\r\n\r\n");
    // The program answers in the same connection, after the file.
    let all = [one("/_a/b.22222222.png"), one("/_a/a.11111111.png"), one("/_a/none.png"), one("/b")].concat();
    send(&mut connection, all.as_bytes());
    let (status, headers, body) = answer_bytes(&mut connection);
    assert!(status == "HTTP/1.1 200 OK" && body == film, "{status}: {} bytes", body.len());
    for expected in ["etag: \"22222222\"", "content-type: image/png", "x-content-type-options: nosniff"] {
        assert!(headers.iter().any(|header| header == expected), "{expected}: {headers:?}");
    }
    assert_eq!(answer(&mut connection).2, "small");
    let part = b"GET /_a/b.22222222.png HTTP/1.1\r\nHost: a\r\nRange: bytes=100-2000099\r\n\r\n";
    send(&mut connection, part);
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 404 Not Found");
    assert_eq!(answer(&mut connection).2, "GET http://a/b \"\" true");
    let (status, _, body) = answer_bytes(&mut connection);
    assert!(status == "HTTP/1.1 206 Partial Content" && body == film[100..2_000_100], "{status}: {}", body.len());
}

fn a_file_of_the_program(server: &Server) {
    let film = film();
    let mut connection = connect(server);
    let mut ask = |more: &str| {
        send(&mut connection, format!("GET /film HTTP/1.1\r\nHost: a\r\n{more}\r\n").as_bytes());
        answer_bytes(&mut connection)
    };
    let (status, headers, body) = ask("");
    assert!(status == "HTTP/1.1 200 OK" && body == film, "{status}: {} bytes", body.len());
    assert!(headers.iter().any(|header| header == "accept-ranges: bytes"), "{headers:?}");
    assert!(!headers.iter().any(|header| header.starts_with(':')), "{headers:?}");
    let tag = headers.iter().find_map(|header| header.strip_prefix("etag: ")).expect("a tag").to_owned();
    let (status, headers, body) = ask("Range: bytes=100-2000099\r\n");
    assert!(status == "HTTP/1.1 206 Partial Content" && body == film[100..2_000_100], "{status}: {}", body.len());
    let range = format!("content-range: bytes 100-2000099/{}", film.len());
    assert!(headers.contains(&range), "{headers:?}");
    let known = format!("GET /film HTTP/1.1\r\nHost: a\r\nConnection: close\r\nIf-None-Match: {tag}\r\n\r\n");
    send(&mut connection, known.as_bytes());
    let mut all = String::new();
    connection.read_to_string(&mut all).expect("the server closes");
    assert!(all.starts_with("HTTP/1.1 304 Not Modified\r\n") && all.ends_with("\r\n\r\n"), "{all}");
    assert!(!all.contains("content-type"), "{all}");
}

fn a_file_in_http2(server: &Server) {
    const WINDOW: u32 = 65_535;
    let film = film();
    let (mut connection, mut encoder) = connect_http2(server, WINDOW);
    let (first, second) = (get(&mut encoder, 1, "/_a/b.22222222.png"), get(&mut encoder, 3, "/other"));
    send(&mut connection, &[first, second].concat());
    let (mut body, mut is_other, mut is_whole) = (Vec::new(), false, false);
    while !(is_other && is_whole) {
        let (kind, flags, stream, payload) = next_frame(&mut connection);
        if kind != frames::DATA {
            continue;
        }
        let length = u32::try_from(payload.len()).expect("a short frame").to_be_bytes();
        if stream == 3 {
            // The file does not hold the other answer.
            assert!(!is_whole);
            is_other = true;
        } else {
            body.extend(payload);
            is_whole = flags & flag::END_STREAM != 0;
        }
        if length != [0; 4] {
            let of_stream = if is_whole { Vec::new() } else { frame(frames::WINDOW_UPDATE, 0, 1, &length) };
            send(&mut connection, &[frame(frames::WINDOW_UPDATE, 0, 0, &length), of_stream].concat());
        }
    }
    assert!(body == film, "{} bytes", body.len());
}

fn a_file_that_is_shorter_than_it_was(server: &Server) {
    let path = folder(server.0.id()).join("b.22222222.png");
    std::fs::OpenOptions::new().write(true).open(path).and_then(|file| file.set_len(1000)).expect("a shorter file");
    let mut connection = connect(server);
    send(&mut connection, b"GET /_a/b.22222222.png HTTP/1.1\r\nHost: a\r\n\r\n");
    let mut all = Vec::new();
    connection.read_to_end(&mut all).expect("the server closes");
    assert!(all.ends_with(&film()[..1000]));
    let (mut connection, mut encoder) = connect_http2(server, 65_535);
    let request = get(&mut encoder, 1, "/_a/b.22222222.png");
    send(&mut connection, &request);
    let reset = std::iter::repeat_with(|| next_frame(&mut connection)).find(|found| found.0 == frames::RST_STREAM);
    assert_eq!(reset.map(|found| (found.2, found.3)), Some((1, code::INTERNAL_ERROR.to_be_bytes().to_vec())));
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
    a_work_after_the_answer(&server);
    a_request_with_a_time_of_its_own(&server);
    a_client_that_leaves_before_its_answer(&server);
    clients_that_are_late(&server);
    requests_of_http2(&server);
    clients_of_http2_that_abuse(&server);
    assets_of_the_executable_and_of_a_file(&server);
    a_file_of_the_program(&server);
    a_file_in_http2(&server);
    a_file_that_is_shorter_than_it_was(&server);
    println!("the server answers over sockets: ok");
}
