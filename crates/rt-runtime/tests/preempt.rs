//! Preemption for compiled code (002 FR-019, D-057): the program exports the C symbol `rt_need_preempt`, which stays
//! false while a task is within its quota, becomes true once the task quota has run out, and is false again after the
//! task yields. `rt_runtime::need_preempt` is the same flag for Rust. One engine per process (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::time::{Duration, Instant};

use rt_engine::engine::core::preempt::rt_need_preempt;
use rt_engine::engine::core::reactor::later;
use rt_runtime::{CoreId, Runtime, need_preempt};

/// The task quota of the runtime under test.
const QUOTA: Duration = Duration::from_millis(2);
/// How long a task may spin before the flag must have been raised: the quota and the timer's slack.
const RAISED_WITHIN: Duration = Duration::from_millis(50);

/// Whether this program's symbol table names `rt_need_preempt`, the symbol compiled code links against.
fn symbol_is_exported() -> bool {
    let exe = std::fs::read(std::env::current_exe().expect("this program")).unwrap_or_default();
    exe.windows(b"rt_need_preempt\0".len()).any(|w| w == b"rt_need_preempt\0")
}

/// Spins until the flag is raised and returns how long that took, or `None` after `RAISED_WITHIN`.
fn spin_until_preempted() -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < RAISED_WITHIN {
        if rt_need_preempt() {
            return Some(start.elapsed());
        }
        std::hint::spin_loop();
    }
    None
}

async fn check() -> Result<(), String> {
    // A fresh task starts within its quota.
    later().await.map_err(|e| format!("{e:?}"))?;
    if rt_need_preempt() || need_preempt() {
        return Err("the flag is raised at the start of a task".to_owned());
    }
    let waited = spin_until_preempted().ok_or("the flag was not raised within 50 ms of spinning")?;
    if waited < QUOTA / 2 {
        return Err(format!("the flag was raised after {waited:?}, before the quota of {QUOTA:?}"));
    }
    if !need_preempt() {
        return Err("need_preempt() disagrees with rt_need_preempt()".to_owned());
    }
    later().await.map_err(|e| format!("{e:?}"))?;
    if rt_need_preempt() {
        return Err("the flag stays raised after the task yielded".to_owned());
    }
    Ok(())
}

pub(crate) fn main() {
    if !symbol_is_exported() {
        eprintln!("failed: the program has no symbol rt_need_preempt");
        std::process::exit(1);
    }
    let runtime = Runtime::builder().cores(1).memory_per_core(256 << 20).task_quota(QUOTA).build().expect("build");
    let code = runtime.run(|_: CoreId| async {
        match check().await {
            Ok(()) => 0,
            Err(reason) => {
                eprintln!("failed: {reason}");
                1
            }
        }
    });
    std::process::exit(code);
}
