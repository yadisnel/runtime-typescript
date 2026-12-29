//! The end of a server (054 FR-004, FR-005, FR-006): the requests that it has accepted end, and its hooks run.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::{Ended, Server};
use rt_e2e::toolchain::Toolchain;

const CONNECTIONS: usize = 16;
/// `shutdown.drain` of the program.
const DRAIN: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(10);
/// Enough for the server to read what was sent.
const MOMENT: Duration = Duration::from_millis(150);

fn program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        Toolchain::install(folder).program("lifecycle", &folder.join("shutdown"))
    })
}

fn started(cores: &str) -> Server {
    let server = Server::start(program(), &[("RT_CORES", cores)]);
    let start = Instant::now();
    while Client::connect(server.address).get("/_rt/health").status != 200 {
        assert!(start.elapsed() < PATIENCE, "it is never ready");
        thread::sleep(Duration::from_millis(5));
    }
    server
}

/// Stops the server after a request of `path`, on one core.
fn ended_after(path: &str) -> (Ended, Duration) {
    let server = started("1");
    let mut client = Client::connect(server.address);
    client.send(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes());
    thread::sleep(MOMENT);
    let begin = Instant::now();
    (server.stop(), begin.elapsed())
}

// covers 054/FR-004, 054/FR-005, 054/SC-002
#[test]
fn the_accepted_requests_end_before_the_process() {
    let server = started("2");
    let is_ending = AtomicBool::new(false);
    thread::scope(|scope| {
        let connection = || {
            let mut client = Client::connect(server.address);
            loop {
                // A request that is sent before the signal has its answer, and the last one says that it is the last.
                let was_ending = is_ending.load(Ordering::SeqCst);
                let answer = client.get("/slow");
                assert_eq!(answer.status, 200);
                if answer.header("connection") == Some("close") {
                    assert!(client.is_closed());
                    return;
                }
                assert!(!was_ending, "the connection goes on");
            }
        };
        let connections: Vec<_> = (0..CONNECTIONS).map(|_| scope.spawn(connection)).collect();
        thread::sleep(MOMENT);
        server.signal("TERM");
        thread::sleep(MOMENT);
        is_ending.store(true, Ordering::SeqCst);
        for connection in connections {
            connection.join().expect("each request is answered");
        }
    });
    let ended = server.ended();
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    for core in 0..2 {
        assert!(ended.errors.contains(&format!("stopped core {core}\nstopped first hook")), "{}", ended.errors);
    }
}

// covers 054/FR-005
#[test]
fn what_does_not_end_in_its_time_is_cancelled() {
    let (ended, took) = ended_after("/never");
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    assert!(ended.errors.contains("1 connections did not finish") && ended.errors.contains("stopped core 0"));
    assert!(took >= DRAIN && took < DRAIN * 2, "{took:?}");
}

// covers 054/FR-005
#[test]
fn a_hook_that_fails_ends_the_process_with_1() {
    let (ended, _) = ended_after("/fails-at-the-end");
    assert_eq!(ended.code, Some(1));
    assert!(ended.errors.contains("RangeError: the last hook") && ended.errors.contains("stopped core 0"));
    let (ended, took) = ended_after("/hangs-at-the-end");
    assert_eq!(ended.code, Some(1));
    assert!(ended.errors.contains("did not end in 2s") && took >= DRAIN, "{took:?} {}", ended.errors);
}

// covers 054/FR-006
#[test]
fn a_second_signal_ends_the_process_at_once() {
    let server = started("2");
    let mut client = Client::connect(server.address);
    client.send(b"GET /never HTTP/1.1\r\nhost: localhost\r\n\r\n");
    thread::sleep(MOMENT);
    server.signal("INT");
    thread::sleep(MOMENT);
    let begin = Instant::now();
    assert_eq!(server.stop().code, Some(130));
    assert!(begin.elapsed() < DRAIN / 2);
}
