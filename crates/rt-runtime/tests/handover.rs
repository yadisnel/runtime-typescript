//! The handover of listeners between two processes: the old process serves its listening descriptors at a
//! path, the new one takes them by name and serves on the same port, the old one stops accepting on every core and
//! ends, and no connection fails during the switch. A stale socket file is reused, a path another process serves is
//! refused, and a malformed message is answered with an error. One engine per process: each case runs this program
//! again with `RT_HANDOVER_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};

use rt_engine::engine::net::fd_passing::send_fds;
use rt_runtime::{handover_listen, handover_take};

#[path = "common/handover_server.rs"]
mod server;

use server::{CASE_VAR, ended_well, run_case, spawn, stop, temp_path, wait_for, who_answers};

/// The switch from an old process to a new one under a steady stream of connections.
fn switch() -> Vec<String> {
    let mut failures = Vec::new();
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let path = temp_path("switch");
    let mut old = spawn("old", port, &path);
    let deadline = Instant::now() + Duration::from_secs(10);
    wait_for(port, "old", deadline);
    let mut new = spawn("new", port, &path);
    let (mut olds, mut news, mut failed) = (0, 0, Vec::new());
    while news < 50 && Instant::now() < deadline + Duration::from_secs(10) {
        match who_answers(port) {
            Ok(who) if who == "old" => olds += 1,
            Ok(who) if who == "new" => news += 1,
            Ok(other) => failed.push(format!("answered `{other}`")),
            Err(e) => failed.push(format!("{e}, after {olds} old and {news} new answers")),
        }
    }
    if !failed.is_empty() || news < 50 {
        failures.push(format!("switch: {olds} old, {news} new, failed {failed:?}"));
    }
    if !ended_well(&mut old, Duration::from_secs(10)) {
        failures.push("switch: the old process did not end with code 0".to_owned());
    }
    if path.exists() {
        failures.push("switch: the handover socket file is still there".to_owned());
    }
    // Every core of the new process took its descriptor and serves until it is told to stop.
    if !stop(&mut new, port) {
        failures.push("switch: the new process did not end with code 0".to_owned());
    }
    failures
}

/// A stale socket file is reused, and a path another process serves is refused.
fn paths() -> Vec<String> {
    let mut failures = Vec::new();
    let stale = temp_path("stale");
    drop(UnixListener::bind(&stale).expect("a socket file nobody serves"));
    match handover_listen(&stale) {
        Ok(server) => {
            if server.path() != stale {
                failures.push("stale: another path".to_owned());
            }
            let mode = std::fs::metadata(&stale).expect("the socket file").permissions().mode() & 0o777;
            if mode != 0o600 {
                failures.push(format!("stale: others may take the listeners, {mode:o}"));
            }
        }
        Err(e) => failures.push(format!("stale: {e}")),
    }
    let busy = temp_path("busy");
    let _held = UnixListener::bind(&busy).expect("a served socket");
    match handover_listen(&busy) {
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {}
        other => failures.push(format!("busy: {other:?}")),
    }
    let _ = std::fs::remove_file(&busy);
    failures
}

/// A predecessor whose message names fewer listeners than it sends descriptors gets an error answer.
fn malformed() -> Vec<String> {
    let path = temp_path("malformed");
    let listener = UnixListener::bind(&path).expect("bind");
    let predecessor = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let file = std::fs::File::open("/dev/null").expect("/dev/null");
        send_fds(&stream, b"http\t127.0.0.1:1\n", &[file.as_fd(), file.as_fd()]).expect("send");
        let mut reply = String::new();
        (&stream).read_to_string(&mut reply).expect("reply");
        reply
    });
    let taken = handover_take(&path);
    let reply = predecessor.join().expect("predecessor");
    let _ = std::fs::remove_file(&path);
    let mut failures = Vec::new();
    if taken.is_ok() || reply != "error 1 names for 2 descriptors\n" {
        failures.push(format!("malformed: {taken:?}, reply {reply:?}"));
    }
    if handover_take(&temp_path("nobody")).is_ok() {
        failures.push("a path nobody serves was taken".to_owned());
    }
    failures
}

fn run_all() -> i32 {
    let mut failures = switch();
    failures.extend(paths());
    failures.extend(malformed());
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:#?}");
        1
    }
}

pub(crate) fn main() {
    let code = match std::env::var(CASE_VAR) {
        Ok(name) => run_case(&name),
        Err(_) => run_all(),
    };
    std::process::exit(code);
}
