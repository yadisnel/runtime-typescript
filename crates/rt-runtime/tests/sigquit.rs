//! `SIGQUIT` (017 T008, FR-007): each core writes its stack, also one that does not end its turn, and then the requests
//! that it is answering with their age; the process goes on, and says the same the next time. One engine per process:
//! the program runs the case in a child with `RT_SIGQUIT_CASE` set (`harness = false`); the signals come from `kill(1)`.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::hint::black_box;
use std::io::{BufRead as _, BufReader};
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use rt_engine::engine::core::sleep::sleep_steady;
use rt_runtime::{CoreId, Runtime, requests, signals};

const CASE_VAR: &str = "RT_SIGQUIT_CASE";
/// The time that core 1 takes in one turn.
const BUSY: Duration = Duration::from_secs(3);
/// The time in which the lines of a signal arrive.
const PATIENCE: Duration = Duration::from_secs(20);
/// What the child writes when its cores run.
const READY: &str = "ready";

static STOPS: AtomicBool = AtomicBool::new(false);

/// Holds its core without giving it up.
#[inline(never)]
fn hold() {
    let start = Instant::now();
    while start.elapsed() < BUSY {
        black_box(0);
    }
}

async fn wait_for_the_end() {
    while !STOPS.load(Ordering::SeqCst) {
        let _ = sleep_steady(Duration::from_millis(5)).await;
    }
}

async fn case(core: CoreId) -> i32 {
    let _request = requests::begin(if core.0 == 0 { "GET /waits" } else { "GET /holds" });
    if core.0 == 1 {
        eprintln!("{READY}");
        hold();
    }
    wait_for_the_end().await;
    0
}

fn run_case() -> i32 {
    signals::on_shutdown(|| STOPS.store(true, Ordering::SeqCst));
    Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build").run(case)
}

fn send(child: &Child, name: &str) {
    let status = Command::new("kill").args(["-s", name, &child.id().to_string()]).status().expect("kill runs");
    assert!(status.success(), "kill -s {name}");
}

/// The lines of the child, as they come.
fn lines_of(output: ChildStderr) -> Receiver<String> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    receiver
}

/// Reads lines until each of `expected` is part of one, and gives those lines in the order in which they came.
fn wait_for(lines: &Receiver<String>, expected: &[&str]) -> Vec<String> {
    let deadline = Instant::now() + PATIENCE;
    let (mut left, mut read) = (expected.to_vec(), Vec::new());
    while !left.is_empty() {
        let line = lines.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        let line = line.unwrap_or_else(|_| panic!("{left:?} did not come, after {read:#?}"));
        left.retain(|part| !line.contains(part));
        read.push(line);
    }
    read
}

pub(crate) fn main() {
    if std::env::var_os(CASE_VAR).is_some() {
        std::process::exit(run_case());
    }
    let mut child = Command::new(std::env::current_exe().expect("this program"))
        .env(CASE_VAR, "1")
        .stderr(Stdio::piped())
        .spawn()
        .expect("starts");
    let lines = lines_of(child.stderr.take().expect("its errors"));
    wait_for(&lines, &[READY]);
    let all = ["stack on shard 0", "stack on shard 1", "GET /waits ", "GET /holds "];
    // Core 1 holds its turn: its stack comes at once, and its requests when it ends.
    send(&child, "QUIT");
    let read = wait_for(&lines, &all);
    let place = |part: &str| read.iter().position(|line| line.contains(part)).expect("a line that came");
    assert!(place("stack on shard 1") < place("GET /holds "), "{read:#?}");
    assert!(read.iter().any(|line| line == "rt: core 0: requests under way: 1"), "{read:#?}");
    // The process goes on, and the signal does the same again.
    send(&child, "QUIT");
    wait_for(&lines, &all);
    send(&child, "TERM");
    assert_eq!(child.wait().expect("ends").code(), Some(0));
    println!("test sigquit ... ok");
}
