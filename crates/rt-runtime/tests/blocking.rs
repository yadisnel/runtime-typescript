//! The blocking pool (002 FR-017, FR-018): `spawn_blocking` runs the call on a pool thread named `rt-blocking-N`, with
//! nice 5 and the CPUs of the process rather than a core's, and its future completes on the calling core; a panic comes
//! back as `BlockingError::Panicked`; a core with `queue_per_core` calls pending gets `BlockingError::QueueFull`; the
//! default pool has `max(4, 2 × cores)` threads, and the core threads other than core 0 are named `rt-core-N`. One
//! engine per process: each case runs this program again with `RT_BLOCKING_CASE` naming it (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::process::Command;
use std::sync::mpsc;

use rt_runtime::{BlockingError, CoreId, Runtime, core_id, spawn_blocking};

const CASE_VAR: &str = "RT_BLOCKING_CASE";
const CPUS_VAR: &str = "RT_BLOCKING_CPUS";

/// A line of `/proc/thread-self/status`, such as `Cpus_allowed_list`.
fn status_field(field: &str) -> String {
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|line| line.strip_prefix(field).and_then(|rest| rest.strip_prefix(':')))
        .map(|value| value.trim().to_owned())
        .unwrap_or_default()
}

/// The nice value of the calling thread: field 19 of `/proc/thread-self/stat`.
fn this_thread_nice() -> i64 {
    let stat = std::fs::read_to_string("/proc/thread-self/stat").unwrap_or_default();
    let after_name = stat.rsplit(')').next().unwrap_or_default();
    after_name.split_whitespace().nth(16).and_then(|nice| nice.parse().ok()).unwrap_or(i64::MIN)
}

/// The names of the process's threads.
fn thread_names() -> Vec<String> {
    let tasks = std::fs::read_dir("/proc/self/task").map(|entries| entries.flatten().collect::<Vec<_>>());
    tasks
        .unwrap_or_default()
        .iter()
        .filter_map(|task| std::fs::read_to_string(task.path().join("comm")).ok())
        .map(|name| name.trim().to_owned())
        .collect()
}

/// Core 1 checks the pool; core 0 only serves. Returns the first failure.
async fn check_pool(process_cpus: String) -> Result<(), String> {
    let before = core_id();
    let (name, nice, cpus) = spawn_blocking(|| {
        (std::thread::current().name().map(str::to_owned), this_thread_nice(), status_field("Cpus_allowed_list"))
    })
    .await
    .map_err(|e| format!("the call failed: {e}"))?;
    if !name.as_deref().is_some_and(|n| n.starts_with("rt-blocking-")) {
        return Err(format!("the pool thread is named {name:?}"));
    }
    if nice != 5 {
        return Err(format!("the pool thread has nice {nice}"));
    }
    if cpus != process_cpus {
        return Err(format!("the pool thread runs on CPUs {cpus}, the process on {process_cpus}"));
    }
    if core_id() != before {
        return Err(format!("the call returned on {} instead of {before}", core_id()));
    }
    match spawn_blocking(|| -> u32 { panic!("boom in the pool") }).await {
        Err(BlockingError::Panicked(message)) if message.contains("boom in the pool") => {}
        other => return Err(format!("a panic came back as {other:?}")),
    }
    let names = thread_names();
    let pool_threads = names.iter().filter(|n| n.starts_with("rt-blocking-")).count();
    if pool_threads != 4 {
        return Err(format!("the default pool of 2 cores has {pool_threads} threads, not max(4, 2 × 2)"));
    }
    if !names.iter().any(|n| n == "rt-core-1") {
        return Err(format!("no thread is named rt-core-1: {names:?}"));
    }
    Ok(())
}

/// One pool thread and a queue of two calls on the only core.
async fn check_bounded_queue() -> Result<(), String> {
    let (release, wait) = mpsc::channel::<()>();
    let held = spawn_blocking(move || wait.recv().is_ok());
    let queued = spawn_blocking(|| 2);
    match spawn_blocking(|| 3).await {
        Err(BlockingError::QueueFull) => {}
        other => return Err(format!("a third call came back as {other:?}")),
    }
    release.send(()).map_err(|e| e.to_string())?;
    if held.await != Ok(true) || queued.await != Ok(2) {
        return Err("the calls in the queue did not complete".to_owned());
    }
    match spawn_blocking(|| 4).await {
        Ok(4) => Ok(()),
        other => Err(format!("a call after the queue drained came back as {other:?}")),
    }
}

fn run_case(name: &str) -> i32 {
    match name {
        "pool" => {
            let process_cpus = std::env::var(CPUS_VAR).unwrap_or_default();
            let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
            runtime.run(move |core: CoreId| {
                let process_cpus = process_cpus.clone();
                async move {
                    if core.0 != 1 {
                        return 0;
                    }
                    report(check_pool(process_cpus).await)
                }
            })
        }
        "bounded" => {
            let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).blocking(1, 2).build().expect("build");
            runtime.run(|_: CoreId| async { report(check_bounded_queue().await) })
        }
        _ => 100,
    }
}

fn report(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(reason) => {
            println!("failure: {reason}");
            1
        }
    }
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let process_cpus = status_field("Cpus_allowed_list");
    let mut failures = Vec::new();
    for case in ["pool", "bounded"] {
        let output =
            Command::new(&exe).env(CASE_VAR, case).env(CPUS_VAR, &process_cpus).output().expect("the case runs");
        if !output.status.success() {
            failures.push(format!("{case}: {}, {}", output.status, String::from_utf8_lossy(&output.stdout)));
        }
    }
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
