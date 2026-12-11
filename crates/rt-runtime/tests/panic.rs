//! A panic on a core thread prints its message and the stack and ends the process with exit code 101 at once, so the
//! process never keeps running with fewer cores (002 FR-022). A panic before the runtime starts keeps Rust's own
//! behaviour. One engine per process: each case runs this program again with `RT_PANIC_CASE` naming it
//! (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::process::Command;

use rt_runtime::{CoreId, Runtime};

const CASE_VAR: &str = "RT_PANIC_CASE";

fn run_case(name: &str) -> i32 {
    let rt = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
    match name {
        // Core 1 panics; core 0 keeps working for ten seconds and then returns 7, which the process only reaches if it
        // went on with one core.
        "core_panics" => rt.run(|core: CoreId| async move {
            assert!(core.0 != 1, "planned panic on core 1");
            std::thread::sleep(std::time::Duration::from_secs(10));
            7
        }),
        _ => 100,
    }
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let out = Command::new(&exe).env(CASE_VAR, "core_panics").output().expect("runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut failures = Vec::new();
    if out.status.code() != Some(101) {
        failures.push(format!("exit {:?}, not 101", out.status.code()));
    }
    if !stderr.contains("core 1 panicked: planned panic on core 1") {
        failures.push("no panic message".to_owned());
    }
    if !stderr.contains("stack backtrace:") {
        failures.push("no stack".to_owned());
    }
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:?}\n{stderr}");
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
