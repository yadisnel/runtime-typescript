//! A handover under load (002 SC-004): twenty client threads send 1,000 requests per second in all, at a fixed pace,
//! while the old process hands its listeners to the new one; not one request fails, the pace holds at 900 requests per
//! second or more, and both processes answer some of them. One engine per process: the old and new servers run in
//! children (`harness = false`), with the server of `common/handover_server.rs`.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[path = "common/handover_server.rs"]
mod server;

use server::{CASE_VAR, ended_well, run_case, spawn, stop, temp_path, wait_for, who_answers};

/// Client threads, each sending one request every `PERIOD`: 1,000 requests per second in all.
const CLIENTS: u32 = 20;
const PERIOD: Duration = Duration::from_millis(20);
/// The lowest pace accepted, in requests per second.
const MIN_RATE: f64 = 900.0;
/// How long the load runs before the new process starts, and after the old one ended.
const STEADY: Duration = Duration::from_secs(1);

/// What one client thread saw: answers from the old and the new process, and the failures.
#[derive(Default)]
struct Tally {
    old: u64,
    new: u64,
    failed: Vec<String>,
}

/// Sends one request every `PERIOD` until `done` is set.
fn client(port: u16, offset: Duration, done: Arc<AtomicBool>) -> std::thread::JoinHandle<Tally> {
    std::thread::spawn(move || {
        let mut tally = Tally::default();
        let mut next = Instant::now() + offset;
        while !done.load(Ordering::SeqCst) {
            if let Some(wait) = next.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            next += PERIOD;
            match who_answers(port) {
                Ok(who) if who == "old" => tally.old += 1,
                Ok(who) if who == "new" => tally.new += 1,
                Ok(other) => tally.failed.push(format!("answered `{other}`")),
                Err(e) => tally.failed.push(e),
            }
        }
        tally
    })
}

fn run_all() -> i32 {
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a port").port();
    let path = temp_path("load");
    let mut old = spawn("old", port, &path);
    wait_for(port, "old", Instant::now() + Duration::from_secs(10));
    let done = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    let clients: Vec<_> = (0..CLIENTS).map(|i| client(port, PERIOD * i / CLIENTS, Arc::clone(&done))).collect();
    std::thread::sleep(STEADY);
    let mut new = spawn("new", port, &path);
    let old_ended = ended_well(&mut old, Duration::from_secs(15));
    std::thread::sleep(STEADY);
    done.store(true, Ordering::SeqCst);
    let elapsed = started.elapsed().as_secs_f64();
    let tallies: Vec<Tally> = clients.into_iter().map(|c| c.join().expect("a client ends")).collect();
    let new_stopped = stop(&mut new, port);
    let (olds, news): (u64, u64) = (tallies.iter().map(|t| t.old).sum(), tallies.iter().map(|t| t.new).sum());
    let failed: Vec<&String> = tallies.iter().flat_map(|t| &t.failed).collect();
    let requests = u32::try_from(olds + news + failed.len() as u64).unwrap_or(u32::MAX);
    let rate = f64::from(requests) / elapsed;
    println!("{olds} old and {news} new answers, {} failed, {rate:.0} requests per second", failed.len());
    if failed.is_empty() && rate >= MIN_RATE && olds > 0 && news > 0 && old_ended && new_stopped && !path.exists() {
        0
    } else {
        eprintln!("failed: {failed:?}, old ended {old_ended}, new stopped {new_stopped}");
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
