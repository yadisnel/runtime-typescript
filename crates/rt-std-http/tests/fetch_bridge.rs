//! The server over real sockets with a program written in Rust: the answers of a
//! connection that stays open, those of requests that come together, the ones that no program sees, a program that fails,
//! the arena of each request, HTTP/2 and the clients that are late. The program runs itself again as the server (`harness = false`).

#![cfg(target_os = "linux")]

#[path = "fetch_bridge/elsewhere.rs"]
mod elsewhere;
#[path = "fetch_bridge/lines.rs"]
mod lines;
#[path = "fetch_bridge/order.rs"]
mod order;
#[path = "fetch_bridge/tls.rs"]
mod tls;

rt_runtime::use_engine_allocator!();

use std::future::poll_fn;
use std::io::{BufRead as _, BufReader, Read, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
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
use rt_std_http::dev::Dev;
use rt_std_http::fetch_bridge::{Inspectors, Limits, Options, serve};
use rt_std_http::health::Health;
use rt_std_http::request::{now, wait};
use rt_std_http::request_log::RequestLog;
use rt_std_http::security::Security;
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
/// The body of `/megabyte`.
const MEGABYTE: usize = 1 << 20;
/// The limit of the body of a request.
const BODY_LIMIT: usize = 1 << 20;

/// The operations of `std/web/served.ts`.
const FILE: i64 = 6;
const BYTES: i64 = 8;
const STREAM: i64 = 9;
const WRITE: i64 = 10;
const FINISH: i64 = 11;
const ALLOW: i64 = 16;
const PART: i64 = 44;
/// The most bytes that `/upload` takes, over the limit of the others.
const UPLOAD_LIMIT: usize = 4 << 20;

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

/// Runs an operation of `std/web/served.ts` with `bytes`, and gives its number.
async fn asked(operation: i64, numbers: &[i64], bytes: &[u8]) -> i64 {
    let asked = Asked { operation, numbers: numbers.to_vec(), bytes: vec![bytes.to_vec()], ..Asked::default() };
    let ended = if operation == WRITE { wait(asked).await } else { now(asked) };
    ended.expect("the request is open").numbers.first().copied().unwrap_or_default()
}

/// Answers the request `id` with the body that is at `place`.
fn say_apart(id: i64, place: i64) {
    let headers = vec![(":body".to_owned(), place.to_string())];
    end(id, Ok(Reply { status: 200, headers, ..Reply::default() }));
}

/// Answers the request `id` with a body in chunks, as `path` says.
async fn say_in_chunks(id: i64, path: &str) {
    if path == "/bytes" {
        return say_apart(id, asked(BYTES, &[id], b"\xff\0\xfe").await);
    }
    set_limit(id, u64::try_from(SHORT.as_millis()).expect("a short time"));
    let place = asked(STREAM, &[id], b"").await;
    say_apart(id, place);
    asked(WRITE, &[id, place], b"first ").await;
    if path == "/endless" {
        note_left(id, "endless");
        while asked(WRITE, &[id, place], &[b'x'; 10_000]).await == 1 {}
        note("nobody reads".to_owned());
    } else {
        // More than the request has, whose time does not count now.
        let mut alarm = Alarm::default();
        alarm.set(SHORT * 2);
        poll_fn(|context| alarm.poll_rung(context)).await;
        asked(WRITE, &[id, place], b"second").await;
    }
    asked(FINISH, &[id, place, i64::from(path == "/chunks")], b"").await;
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
    let path = folder(std::process::id()).join("b.22222222.png");
    let path = path.to_str().expect("a text").to_owned();
    let opened = wait(Asked { operation: FILE, numbers: vec![id], texts: vec![path], ..Asked::default() });
    let opened = opened.await.unwrap_or_else(|failed| panic!("the film does not open: {:?}", failed.texts));
    let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let headers = vec![
        pair("etag", &opened.texts[0]),
        pair("last-modified", &opened.texts[1]),
        pair("content-type", &opened.texts[2]),
        pair(":body", &opened.numbers[0].to_string()),
    ];
    end(id, Ok(Reply { status: 200, headers, ..Reply::default() }));
}

/// Takes the body of the request `id` as `bodyLimit` does, and answers with its kind and its length, or with its status.
async fn say_uploaded(id: i64) {
    let limit = i64::try_from(UPLOAD_LIMIT).expect("a limit");
    let taken = wait(Asked { operation: ALLOW, numbers: vec![id, limit], ..Asked::default() });
    let numbers = taken.await.expect("the request is open").numbers;
    note(format!("upload {numbers:?}"));
    say(id, format!("{numbers:?}").as_bytes());
}

/// Takes the body of the request `id` in parts, and notes the length of each one.
async fn say_parts(id: i64) {
    let limit = i64::try_from(UPLOAD_LIMIT).expect("a limit");
    let mut length = 0;
    loop {
        let part = wait(Asked { operation: PART, numbers: vec![id, limit], ..Asked::default() });
        let numbers = part.await.expect("the request is open").numbers;
        note(format!("part {numbers:?}"));
        match numbers[..] {
            [2, count] if count > 0 => length += count,
            _ => return say(id, format!("{numbers:?} {length}").as_bytes()),
        }
    }
}

/// The program: it answers with the method, the path and the body.
fn fetch() {
    let id = rt_request_taken();
    let received = read(id, Received::clone);
    let path = received.url.trim_start_matches("http://a");
    if fetch_with_life(id, path) || lines::fetch(id, path) {
        return;
    }
    if received.url.ends_with("/upload") {
        return rt_runtime::spawn(say_uploaded(id));
    }
    if received.url.ends_with("/parts") && received.is_large {
        return rt_runtime::spawn(say_parts(id));
    }
    if received.is_large {
        return end(id, Err(Failure { status: 413, ..Failure::of_program(String::new()) }));
    }
    for path in ["/bytes", "/chunks", "/broken", "/endless"] {
        if received.url.ends_with(path) {
            return rt_runtime::spawn(say_in_chunks(id, path));
        }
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
    for (path, length) in [("/large", LARGE), ("/megabyte", MEGABYTE)] {
        if received.url.ends_with(path) {
            return end(id, Ok(Reply { status: 200, body: vec![b'x'; length], ..Reply::default() }));
        }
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
    let https = tls::served(&folder(std::process::id()));
    let runtime = rt_runtime::Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("the runtime");
    runtime.run(move |_| async move {
        let connections = Settings { timeouts: TIMEOUTS, holds_large: true, ..Settings::default() };
        let request_ms = u64::try_from(REQUEST.as_millis()).expect("a short time");
        let options = Options {
            handler: fetch,
            protocol: None,
            https,
            tls: None,
            server: None,
            redirects: None,
            limits: Limits { connections, request_ms, ..Limits::default() },
            shows_errors: false,
            assets: assets(),
            routing: elsewhere::routing(),
            proxies: elsewhere::proxies(),
            health: Health::default(),
            inspectors: Inspectors {
                profile: |_| Box::pin(std::future::ready(Ok(Vec::new()))),
                heap: || Box::pin(std::future::ready(Vec::new())),
            },
            dev: Dev::of(|name| std::env::var(name).ok()),
            security: Security::default(),
            log: RequestLog::default(),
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

/// The process, its port and what it writes.
struct Server(Child, u16, lines::Lines);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(folder(self.0.id()));
    }
}

fn free_port() -> u16 {
    let free = TcpListener::bind("127.0.0.1:0").expect("a free port");
    free.local_addr().expect("its address").port()
}

fn start() -> Server {
    start_with(&[])
}

fn start_with(variables: &[(&str, String)]) -> Server {
    let port = free_port();
    let program = std::env::current_exe().expect("the test program");
    let mut command = Command::new(program);
    command.env(PORT_VARIABLE, port.to_string()).envs(variables.iter().cloned()).stdout(Stdio::piped());
    let mut child = command.spawn().expect("the server");
    let lines = lines::Lines::of(child.stdout.take().expect("its output"));
    let server = Server(child, port, lines);
    let begin = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(begin.elapsed() < START, "the server does not listen");
        std::thread::sleep(Duration::from_millis(20));
    }
    server
}

/// The status line, the headers and the body of the next answer.
fn answer(reader: &mut BufReader<impl Read>) -> (String, Vec<String>, String) {
    let (status, headers, body) = answer_bytes(reader);
    (status, headers, String::from_utf8(body).expect("a text"))
}

fn answer_bytes(reader: &mut BufReader<impl Read>) -> (String, Vec<String>, Vec<u8>) {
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

/// A client that takes longer than the idle time for each piece of an answer, and reads all the time, gets it whole.
fn a_client_that_reads_slowly(server: &Server) {
    const STEP: usize = 100_000;
    let film = film();
    let mut connection = connect(server).into_inner();
    let request = "GET /_a/b.22222222.png HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n";
    connection.write_all(request.as_bytes()).expect("the request");
    let mut all = Vec::new();
    loop {
        let before = all.len();
        (&mut connection).take(STEP as u64).read_to_end(&mut all).expect("the connection goes on");
        if all.len() - before < STEP {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(all.ends_with(&film), "{} bytes", all.len());
}

/// Also the answers that no program sees are protected.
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

/// The memory of the server, in bytes.
fn memory_of(server: &Server) -> usize {
    let status = std::fs::read_to_string(format!("/proc/{}/status", server.0.id())).expect("the server runs");
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:")).expect("its memory");
    line.trim().trim_end_matches(" kB").parse::<usize>().expect("a number") << 10
}

/// A client that asks for much and does not read makes the server hold a few answers, and gets all once it reads.
fn a_client_that_asks_and_does_not_read(server: &Server) {
    const REQUESTS: usize = 800;
    /// Those of the requests that run at once, with what the program and the allocator keep of them.
    const HELD: usize = 64;
    let mut connection = connect(server);
    let before = memory_of(server);
    send(&mut connection, b"GET /megabyte HTTP/1.1\r\nHost: a\r\n\r\n".repeat(REQUESTS).as_slice());
    std::thread::sleep(Duration::from_millis(500));
    let held = memory_of(server).saturating_sub(before);
    assert!(held < HELD * MEGABYTE, "{held}");
    for n in 0..REQUESTS {
        assert_eq!(answer_bytes(&mut connection).2.len(), MEGABYTE, "{n}");
    }
}

fn requests_without_program(server: &Server) {
    let large = format!("POST / HTTP/1.1\r\nHost: a\r\nContent-Length: {}\r\n\r\n", BODY_LIMIT + 1);
    for (request, status) in [
        ("TRACE / HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 501 Not Implemented"),
        ("GET http://u:p@a/ HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 400 Bad Request"),
        (large.as_str(), "HTTP/1.1 413 Content Too Large"),
        ("GET /_rt/health HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 200 OK"),
        ("POST /_rt/live HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 405 Method Not Allowed"),
        ("POST http://a/_rt/live HTTP/1.1\r\nHost: b\r\n\r\n", "HTTP/1.1 405 Method Not Allowed"),
        ("POST /x/../_rt/live HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 405 Method Not Allowed"),
        ("CONNECT a:443 HTTP/1.1\r\nHost: a\r\n\r\n", "HTTP/1.1 501 Not Implemented"),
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

/// The requests that work after their answers count for their connection, which reads again when they end.
fn many_works_after_the_answers(server: &Server) {
    // More than run at once.
    const WORKS: usize = 150;
    let mut connection = connect(server);
    for _ in 0..WORKS {
        send(&mut connection, b"GET /work HTTP/1.1\r\nHost: a\r\n\r\n");
        assert_eq!(answer(&mut connection).2, "before the work");
    }
    std::thread::sleep(SHORT * 2);
    assert_eq!(notes(server), vec!["worked true"; WORKS].join(", "));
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

/// Sends the head of a `POST /upload` with a body of `length` bytes, and waits until the server asks for it.
fn begin_upload(server: &Server, length: usize) -> BufReader<TcpStream> {
    let mut connection = connect(server);
    let head = format!("POST /upload HTTP/1.1\r\nHost: a\r\nExpect: 100-continue\r\nContent-Length: {length}\r\n\r\n");
    send(&mut connection, head.as_bytes());
    let mut line = String::new();
    connection.read_line(&mut line).expect("a line");
    assert_eq!(line, "HTTP/1.1 100 Continue\r\n");
    connection.read_line(&mut line).expect("the end of the head");
    connection
}

fn bodies_past_their_limit(server: &Server) {
    // It takes longer than the request has, whose time begins when all of it is here.
    let half = UPLOAD_LIMIT / 2;
    let mut connection = begin_upload(server, 2 * half);
    let pieces = 5;
    for piece in 0..pieces {
        std::thread::sleep(REQUEST / (pieces - 1));
        let length = if piece == 0 { 2 * half - usize::try_from(pieces - 1).expect("a count") } else { 1 };
        send(&mut connection, &vec![b'x'; length]);
    }
    assert_eq!(answer(&mut connection).2, format!("[1, {}]", 2 * half));
    // The connection goes on.
    send(&mut connection, b"GET /a HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 201 Made");
    // One that is longer than what the program takes does not come.
    let mut connection = connect(server);
    let head = format!("POST /upload HTTP/1.1\r\nHost: a\r\nContent-Length: {}\r\n\r\n", UPLOAD_LIMIT + 1);
    send(&mut connection, head.as_bytes());
    assert_eq!(answer(&mut connection).2, "[4, 413]");
    assert!(time_to_the_end(&mut connection) < Duration::from_millis(TIMEOUTS.idle_ms));
    // One that sends all of it without waiting gets the answer too.
    let mut connection = connect(server);
    send(&mut connection, head.as_bytes());
    send(&mut connection, &vec![b'x'; UPLOAD_LIMIT + 1]);
    assert_eq!(answer(&mut connection).2, "[4, 413]");
    // A client that sends no more loses its request, and one that leaves tells the program.
    let mut connection = begin_upload(server, UPLOAD_LIMIT);
    send(&mut connection, b"abc");
    assert_eq!(answer(&mut connection).2, "[4, 408]");
    notes(server);
    let mut connection = begin_upload(server, UPLOAD_LIMIT);
    send(&mut connection, b"abc");
    drop(connection);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(notes(server), "upload [4, 400]");
}

/// The program has the first part before the client sends the second one, and the end closes a body that is too long.
fn a_body_in_parts(server: &Server) {
    let mut connection = connect(server);
    notes(server);
    send(&mut connection, b"POST /parts HTTP/1.1\r\nHost: a\r\nContent-Length: 2000000\r\n\r\nabc");
    std::thread::sleep(SHORT / 4);
    assert_eq!(notes(server), "part [2, 3]");
    send(&mut connection, &vec![b'x'; 2_000_000 - 3]);
    assert_eq!(answer(&mut connection).2, "[2, 0] 2000000");
    // The connection goes on.
    send(&mut connection, b"GET /a HTTP/1.1\r\nHost: a\r\n\r\n");
    assert_eq!(answer(&mut connection).0, "HTTP/1.1 201 Made");
    // A client that sends no more loses its request after the part that came.
    let mut connection = connect(server);
    send(&mut connection, b"POST /parts HTTP/1.1\r\nHost: a\r\nContent-Length: 2000000\r\n\r\nabc");
    assert_eq!(answer(&mut connection).2, "[4, 408] 3");
}

fn a_body_past_its_limit_in_http2(server: &Server) {
    let (mut connection, mut encoder) = connect_http2(server, 65_535);
    let length = BODY_LIMIT + 1;
    let text = length.to_string();
    let fields = [
        (":method", "POST"),
        (":scheme", "http"),
        (":authority", "a"),
        (":path", "/upload"),
        ("content-length", &text),
    ];
    let block = encoder.encode(&fields.map(|(name, value)| Field::new(name, value)));
    send(&mut connection, &frame(frames::HEADERS, flag::END_HEADERS, 1, &block));
    // The windows of the connection and of the stream, which the server gives back once the program takes the body.
    let (mut windows, mut left, mut found) = ([65_535, 65_535], length, None);
    while found.is_none() {
        let room = windows.into_iter().min().unwrap_or_default().min(left).min(16_384);
        if room > 0 {
            left -= room;
            windows = windows.map(|window| window - room);
            let flags = if left == 0 { flag::END_STREAM } else { 0 };
            send(&mut connection, &frame(frames::DATA, flags, 1, &vec![b'x'; room]));
            continue;
        }
        let (kind, _, stream, payload) = next_frame(&mut connection);
        if kind == frames::WINDOW_UPDATE {
            let more = u32::from_be_bytes(payload.try_into().expect("a window"));
            windows[usize::from(stream == 1)] += usize::try_from(more).expect("a length");
        } else if kind == frames::DATA {
            found = Some(String::from_utf8(payload).expect("a text"));
        }
    }
    assert_eq!(found, Some(format!("[1, {length}]")));
    notes(server);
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
    assert!(!all.contains("\ncontent-type:"), "{all}");
}

fn bodies_in_chunks(server: &Server) {
    let mut connection = connect(server);
    let one = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: a\r\n\r\n");
    send(&mut connection, one("/bytes").as_bytes());
    assert_eq!(answer_bytes(&mut connection).2, b"\xff\0\xfe");
    // The body of a `HEAD` does not come, and the connection goes on.
    let head = "HEAD /chunks HTTP/1.1\r\nHost: a\r\n\r\n";
    send(&mut connection, [head, &one("/chunks"), &one("/broken")].concat().as_bytes());
    let mut all = String::new();
    connection.read_to_string(&mut all).expect("the server closes");
    let answers: Vec<&str> = all.split("HTTP/1.1 200 OK\r\n").collect();
    assert_eq!(answers.len(), 4, "{all}");
    assert!(answers[1].ends_with("\r\n\r\n") && !answers[1].contains("first"), "{all}");
    assert!(answers[2].ends_with("\r\n\r\n6\r\nfirst \r\n6\r\nsecond\r\n0\r\n\r\n"), "{all}");
    assert!(answers[3].contains("6\r\nfirst \r\n") && !answers[3].contains("\r\n0\r\n"), "{all}");
    assert!(!all.contains(":body"), "{all}");
}

fn a_client_that_leaves_a_body_in_chunks(server: &Server) {
    let mut connection = connect(server);
    send(&mut connection, b"GET /endless HTTP/1.1\r\nHost: a\r\n\r\n");
    let mut some = vec![0; 100_000];
    connection.read_exact(&mut some).expect("a part of the body");
    drop(connection);
    let start = Instant::now();
    let mut found = String::new();
    while !(found.contains("endless Client") && found.contains("nobody reads")) {
        assert!(start.elapsed() < START, "{found}");
        let mut connection = connect(server);
        send(&mut connection, b"GET /notes HTTP/1.1\r\nHost: a\r\n\r\n");
        found.push_str(&answer(&mut connection).2);
    }
}

fn a_body_in_chunks_of_http2(server: &Server) {
    let (mut connection, mut encoder) = connect_http2(server, 65_535);
    let requests = [get(&mut encoder, 1, "/chunks"), get(&mut encoder, 3, "/broken")].concat();
    send(&mut connection, &requests);
    let (mut body, mut is_whole, mut is_cut) = (Vec::new(), false, false);
    while !(is_whole && is_cut) {
        let (kind, flags, stream, payload) = next_frame(&mut connection);
        if stream == 1 && kind == frames::DATA {
            body.extend(payload);
            is_whole = flags & flag::END_STREAM != 0;
        }
        is_cut |= stream == 3 && kind == frames::RST_STREAM;
    }
    assert_eq!(body, b"first second");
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
    lines::a_line_of_each_request(&server);
    lines::the_bytes_of_each_body(&server);
    requests_of_one_connection(&server);
    the_client_of_a_request(&server);
    the_headers_that_protect(&server);
    requests_that_come_together(&server);
    a_client_that_asks_and_does_not_read(&server);
    requests_without_program(&server);
    a_program_that_fails(&server);
    a_client_that_leaves(&server);
    a_program_slower_than_an_idle_connection(&server);
    a_program_that_is_late(&server);
    a_work_after_the_answer(&server);
    many_works_after_the_answers(&server);
    a_request_with_a_time_of_its_own(&server);
    a_client_that_leaves_before_its_answer(&server);
    order::a_client_that_leaves_with_a_request_behind(&server);
    clients_that_are_late(&server);
    a_client_that_reads_slowly(&server);
    requests_of_http2(&server);
    clients_of_http2_that_abuse(&server);
    assets_of_the_executable_and_of_a_file(&server);
    a_file_of_the_program(&server);
    order::requests_behind_files(&server);
    bodies_past_their_limit(&server);
    a_body_in_parts(&server);
    a_body_past_its_limit_in_http2(&server);
    bodies_in_chunks(&server);
    a_body_in_chunks_of_http2(&server);
    a_client_that_leaves_a_body_in_chunks(&server);
    a_file_in_http2(&server);
    a_file_that_is_shorter_than_it_was(&server);
    lines::the_ends_of_the_requests(&server);
    tls::a_server_with_tls();
    elsewhere::a_server_with_another_behind();
    println!("the server answers over sockets: ok");
}
