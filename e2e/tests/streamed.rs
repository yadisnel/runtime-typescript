//! Bodies that come and go in parts, asked from outside: when each chunk reaches the client, and how much
//! memory 1 GiB takes.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

const TICKS: usize = 5;
/// The time between two chunks of `/ticks`.
const EVERY: Duration = Duration::from_millis(100);
/// How long 1 GiB may take in a build of development on a machine that does other things.
const PATIENCE: Duration = Duration::from_mins(10);
const GIB: usize = 1 << 30;
const PART: usize = 64 * 1024;
/// The most that the memory of the server may grow, in the units of `/proc`.
const MOST_KIB: u64 = 16 * 1024;

fn program(name: &str) -> (PathBuf, PathBuf) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).expect("a folder");
    let program = Toolchain::install(&folder).program("streamed", &folder.join("streamed"));
    (program, folder)
}

/// The value of a field of `/proc/<process>/status`, in KiB.
fn memory(process: u32, field: &str) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{process}/status")).expect("the state of the server");
    let line = status.lines().find_map(|line| line.strip_prefix(field)).expect("the field");
    line.trim_matches([':', '\t', ' ']).trim_end_matches(" kB").parse().expect("a number")
}

/// How much the memory of the server grows while `work` runs, at most, over what it has at rest.
fn growth(server: &Server, work: impl FnOnce()) -> u64 {
    let mut client = Client::connect(server.address);
    assert_eq!(client.get("/").body, "ready");
    let process = server.id();
    let idle = memory(process, "VmRSS");
    // From here the highest mark counts again.
    std::fs::write(format!("/proc/{process}/clear_refs"), "5").expect("the mark goes back");
    work();
    memory(process, "VmHWM").saturating_sub(idle)
}

fn connect(server: &Server) -> BufReader<TcpStream> {
    let stream = TcpStream::connect(server.address).expect("a connection");
    stream.set_read_timeout(Some(PATIENCE)).expect("a limit for the wait");
    BufReader::new(stream)
}

/// Checks that the file at `path` is right gzip.
fn check(path: &Path) {
    let status = Command::new("gzip").arg("-t").arg(path).status().expect("gzip runs");
    assert!(status.success(), "{} is no gzip", path.display());
}

/// Reads a body in chunks, and gives how many bytes it has.
fn length_of(from: &mut BufReader<TcpStream>) -> usize {
    let mut length = 0;
    loop {
        let mut size = String::new();
        from.read_line(&mut size).expect("the size of a chunk");
        let size = usize::from_str_radix(size.trim_end(), 16).expect("a size");
        let mut chunk = vec![0; size + 2];
        from.read_exact(&mut chunk).expect("a chunk");
        if size == 0 {
            return length;
        }
        length += size;
    }
}

/// A server that `serve` runs with its only connection, after the head of the request, and what it gives.
fn asked<T: Send + 'static>(serve: impl FnOnce(BufReader<TcpStream>) -> T + Send + 'static) -> (String, Receiver<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let address = format!("http://{}/", listener.local_addr().expect("its address"));
    let (says, given) = channel();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the request");
        let mut from = BufReader::new(stream);
        let mut line = String::new();
        while line != "\r\n" {
            line.clear();
            assert_ne!(from.read_line(&mut line).expect("a field"), 0, "the head is not whole");
        }
        // The test may have ended.
        let _ = says.send(serve(from));
    });
    (address, given)
}

#[test]
fn a_request_of_one_gibibyte_goes_with_less_memory_than_its_body() {
    let (program, _) = program("streamed-sent");
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let (to, _given) = asked(|mut from| {
        let length = length_of(&mut from).to_string();
        let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{length}", length.len());
        from.get_mut().write_all(answer.as_bytes()).expect("the program reads");
    });
    let growth = growth(&server, || {
        let mut stream = connect(&server);
        let request = format!("GET /sent?to={to} HTTP/1.1\r\nhost: localhost\r\n\r\n");
        stream.get_mut().write_all(request.as_bytes()).expect("a request");
        assert_eq!(Client::over(stream.into_inner()).answer().body, GIB.to_string());
    });
    assert!(growth < MOST_KIB, "{growth} KiB more than at rest");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn a_request_that_is_cancelled_leaves_a_server_that_does_not_read() {
    let (program, _) = program("streamed-stalled");
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let (goes_on, waits) = channel::<()>();
    let (to, given) = asked(move |mut from| {
        waits.recv_timeout(PATIENCE).expect("the end of the request");
        // What the system had comes, and then the end or a reset: no end of the body.
        let mut left = Vec::new();
        let ended = from.read_to_end(&mut left);
        (left.len(), ended.is_err() || !left.ends_with(b"\r\n0\r\n\r\n"))
    });
    let begin = Instant::now();
    let mut client = Client::connect(server.address);
    assert_eq!(client.get(&format!("/sent?for=300&to={to}")).body, "TimeoutError");
    assert!(begin.elapsed() < Duration::from_secs(20), "{:?}", begin.elapsed());
    goes_on.send(()).expect("the server waits");
    let (length, is_cut) = given.recv_timeout(Duration::from_secs(20)).expect("the connection ends");
    assert!(is_cut && length < GIB, "{length} bytes");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn each_chunk_reaches_the_client_when_it_is_made() {
    let (program, _) = program("streamed-ticks");
    let server = Server::start(&program, &[]);
    let mut stream = connect(&server);
    let begin = Instant::now();
    stream.get_mut().write_all(b"GET /ticks HTTP/1.1\r\nhost: localhost\r\n\r\n").expect("a request");
    let mut times = Vec::new();
    while times.len() < TICKS {
        let mut line = String::new();
        assert_ne!(stream.read_line(&mut line).expect("a line"), 0, "the answer ends after {times:?}");
        if line.trim_end() == format!("tick {}", times.len() + 1) {
            times.push(begin.elapsed());
        }
    }
    for (at, time) in (1_u32..).zip(&times) {
        // Before the next one is made.
        let made = EVERY * at;
        assert!((made..made + EVERY).contains(time), "chunk {at}: {times:?}");
    }
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn the_time_of_a_request_goes_on_while_its_body_comes() {
    let (program, _) = program("streamed-late");
    let server = Server::start(&program, &[]);
    // The route asks the server for its other route, so it needs the port in the address of the request.
    let mut client = Client::connect(server.address);
    client.send(format!("GET /late HTTP/1.1\r\nhost: {}\r\n\r\n", server.address).as_bytes());
    assert_eq!(client.answer().body, "200 tick 1 tick 2 ETIMEDOUT 0");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn a_stream_of_one_gibibyte_goes_to_a_file_with_little_memory() {
    let (program, folder) = program("streamed-packed");
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let path = folder.join("packed.gz");
    let growth = growth(&server, || {
        let mut stream = connect(&server);
        let request = format!("GET /packed?path={} HTTP/1.1\r\nhost: localhost\r\n\r\n", path.display());
        stream.get_mut().write_all(request.as_bytes()).expect("a request");
        assert_eq!(Client::over(stream.into_inner()).answer().body, GIB.to_string());
    });
    check(&path);
    assert!(growth < MOST_KIB, "{growth} KiB more than at rest");
    assert_eq!(server.stop().code, Some(0));
}

#[test]
fn an_upload_of_one_gibibyte_goes_to_a_file_with_little_memory() {
    let (program, folder) = program("streamed-upload");
    let server = Server::start(&program, &[("RT_CORES", "1")]);
    let path = folder.join("upload.gz");
    let growth = growth(&server, || {
        let mut stream = connect(&server).into_inner();
        let head = format!(
            "POST /upload?path={} HTTP/1.1\r\nhost: localhost\r\ncontent-length: {GIB}\r\n\r\n",
            path.display()
        );
        stream.write_all(head.as_bytes()).expect("the head");
        let part = vec![7; PART];
        for _ in 0..GIB / PART {
            stream.write_all(&part).expect("a part of the body");
        }
        assert_eq!(Client::over(stream).answer().body, GIB.to_string());
    });
    check(&path);
    assert!(growth < MOST_KIB, "{growth} KiB more than at rest");
    assert_eq!(server.stop().code, Some(0));
}
