//! The end of a server: the requests that it has accepted end, and its hooks run.

#![cfg(target_os = "linux")]

use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
/// Enough for the server to read what was sent.
const MOMENT: Duration = Duration::from_millis(150);

/// The program `lifecycle`, which is a server, and `worker`, which is none.
fn programs() -> &'static [PathBuf; 2] {
    static PROGRAMS: OnceLock<[PathBuf; 2]> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let toolchain = Toolchain::install(folder);
        ["lifecycle", "worker"].map(|name| toolchain.program(name, &folder.join("shutdown")))
    })
}

fn program() -> &'static Path {
    &programs()[0]
}

fn started(cores: &str) -> Server {
    Server::start(program(), &[("RT_CORES", cores)])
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

#[test]
fn what_does_not_end_in_its_time_is_cancelled() {
    let (ended, took) = ended_after("/never");
    assert_eq!(ended.code, Some(0), "{}", ended.errors);
    assert!(ended.errors.contains("1 connections did not finish") && ended.errors.contains("stopped core 0"));
    assert!(took >= DRAIN && took < DRAIN * 2, "{took:?}");
}

#[test]
fn a_hook_that_fails_ends_the_process_with_1() {
    let (ended, _) = ended_after("/fails-at-the-end");
    assert_eq!(ended.code, Some(1));
    assert!(ended.errors.contains("RangeError: the last hook") && ended.errors.contains("stopped core 0"));
    let (ended, took) = ended_after("/hangs-at-the-end");
    assert_eq!(ended.code, Some(1));
    assert!(ended.errors.contains("did not end in 2s") && took >= DRAIN, "{took:?} {}", ended.errors);
}

/// Runs `worker` until it writes `line`, sends it a signal, and gives its code and what it writes after.
fn worker_ended(argument: &str, line: &str) -> (Option<i32>, Vec<String>) {
    let mut command = Command::new(&programs()[1]);
    command.arg(argument).env_clear().env("RT_CORES", "1").stdin(Stdio::null()).stderr(Stdio::piped());
    let mut process = command.spawn().expect("the program");
    let mut lines = BufReader::new(process.stderr.take().expect("its errors")).lines().map_while(Result::ok);
    assert!(lines.any(|written| written == line), "it does not write {line}");
    let id = process.id().to_string();
    assert!(Command::new("kill").args(["-TERM", &id]).status().expect("a signal").success());
    let begin = Instant::now();
    while process.try_wait().expect("its state").is_none() {
        if begin.elapsed() > DRAIN * 2 {
            process.kill().expect("a process");
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(begin.elapsed() < DRAIN, "it waits for what never ends: {:?}", begin.elapsed());
    (process.wait().expect("its end").code(), lines.collect())
}

#[test]
fn a_program_without_a_server_does_not_wait_for_its_timers() {
    assert_eq!(worker_ended("busy", "working"), (Some(0), vec!["stopped".to_owned()]));
}

#[test]
fn a_start_that_does_not_end_does_not_keep_the_process() {
    assert_eq!(worker_ended("stuck", "starting"), (Some(0), vec!["stopped".to_owned()]));
}

#[test]
fn modules_that_wait_do_not_keep_the_process() {
    assert_eq!(worker_ended("loop", "looping"), (Some(0), vec!["stopped".to_owned()]));
}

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
