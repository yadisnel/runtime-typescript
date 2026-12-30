//! Bodies that come and go in parts, asked from outside: when each chunk reaches the client, and how much
//! memory 1 GiB takes.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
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
    assert_eq!(Client::connect(server.address).get("/late").body, "200 tick 1 tick 2 ETIMEDOUT 0");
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
