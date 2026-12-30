//! The runs of a task that the processes share in Redis, Valkey or NATS (044 FR-010), against the servers of
//! `compose.yaml`.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::Toolchain;

static PROGRAM: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    Toolchain::install(folder).program("queued", &folder.join("queued"))
});

const SERVERS: [&str; 3] = ["redis://redis:6379", "redis://valkey:6379", "nats://nats:4222"];
/// More than the lease of a run, which is 30 s.
const PATIENCE: Duration = Duration::from_secs(60);

/// The name of a task that no run of the tests before has used.
fn new_name(what: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a time after 1970");
    format!("{what}-{}", now.as_nanos())
}

fn started(url: &str, name: &str, more: &[(&str, &str)]) -> Server {
    let variables = [&[("RT_CORES", "1"), ("QUEUE_URL", url), ("QUEUE_NAME", name)], more].concat();
    Server::start(&PROGRAM, &variables)
}

fn add(server: &Server, run: &str) {
    let answer = Client::connect(server.address).get(&format!("/add/{run}"));
    assert_eq!((answer.status, answer.body.as_str()), (200, "added"), "{run}");
}

/// The runs that a process did, once there are `count`.
fn seen(server: &Server, count: usize) -> Vec<String> {
    let start = Instant::now();
    loop {
        let body = Client::connect(server.address).get("/seen").body;
        let lines: Vec<String> = body.lines().map(str::to_owned).collect();
        if lines.len() >= count {
            return lines;
        }
        assert!(start.elapsed() < PATIENCE, "{lines:?}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn done(text: &str) -> String {
    format!("{text} 9007199254740993 7")
}

// covers 044/FR-010
#[test]
fn a_run_waits_for_its_time_its_key_and_its_next_attempt() {
    // Without a server, the core has the runs.
    for url in SERVERS.into_iter().chain([""]) {
        let server = started(url, &new_name("runs"), &[]);
        add(&server, "late?delay=1500&key=k");
        add(&server, "again?key=k");
        add(&server, "fails");
        assert_eq!(seen(&server, 2), [done("fails"), done("late")], "{url}");
        // The key is free once its run has started.
        add(&server, "after?key=k");
        assert_eq!(seen(&server, 3)[2], done("after"), "{url}");
    }
}

// covers 044/FR-010
#[test]
fn another_process_does_the_run_of_one_that_was_killed() {
    for url in SERVERS {
        let name = new_name("killed");
        let stuck = started(url, &name, &[("STUCK", "1")]);
        add(&stuck, "one");
        assert_eq!(seen(&stuck, 1), ["one is stuck"], "{url}");
        let other = started(url, &name, &[]);
        stuck.signal("KILL");
        assert_eq!(seen(&other, 1), [done("one")], "{url}");
    }
}

// covers 044/FR-010, 054/FR-005
#[test]
fn the_runs_that_wait_are_there_for_the_next_process() {
    for url in SERVERS {
        let name = new_name("kept");
        let first = started(url, &name, &[]);
        add(&first, "later?delay=3000");
        assert_eq!(first.stop().code, Some(0), "{url}");
        let second = started(url, &name, &[]);
        assert_eq!(seen(&second, 1), [done("later")], "{url}");
    }
}
