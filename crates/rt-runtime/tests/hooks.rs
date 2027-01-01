//! Per-core hooks: `on_core_start` runs on each core before `main`, `on_core_stop` after it returns,
//! `on_task_end` after each task started with `spawn` ends, and `on_idle` while the core has no ready task, again
//! without sleeping in between as long as one hook says it has more idle work. A task that a core starts while its thread
//! drops what it kept, after `on_core_stop`, runs no hook. One engine per process: the program runs
//! the case in a child with `RT_HOOKS_CASE` set (`harness = false`), and the child prints the events it saw.

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::cell::Cell;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use rt_runtime::{CoreId, Runtime, core_id, on_core_start, on_core_stop, on_idle, on_task_end, spawn};

const CASE_VAR: &str = "RT_HOOKS_CASE";
/// Tasks each core starts.
const TASKS_PER_CORE: u32 = 3;
/// How long the idle hook reports more work after its first call.
const IDLE_WINDOW: Duration = Duration::from_millis(20);
/// When the tasks go on: the core has no timer inside the window.
const TASK_SLEEP: Duration = Duration::from_millis(100);
/// The fewest idle calls inside the window while the hook has work. A core that slept until its next timer would make one.
/// A gap of time would not tell the two apart: another process may take the processor for some milliseconds.
const IDLE_MIN_CALLS: u32 = 10;

static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TASK_ENDS: AtomicU32 = AtomicU32::new(0);
static TASKS_DONE: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// The first idle call of a core, and how many came inside the window.
type IdleCalls = (Option<Instant>, u32);

static IDLE_CALLS: [Mutex<IdleCalls>; 2] = [Mutex::new((None, 0)), Mutex::new((None, 0))];

/// Starts a task when the thread of its core ends, as a connection that says goodbye does.
struct Farewell;

impl Drop for Farewell {
    fn drop(&mut self) {
        spawn(async {});
    }
}

thread_local! {
    static FAREWELL: Cell<Option<Farewell>> = const { Cell::new(None) };
}

fn record(event: String) {
    EVENTS.lock().unwrap_or_else(PoisonError::into_inner).push(event);
}

fn started(core: CoreId) {
    record(format!("start {}", core.0));
}

fn stopped(core: CoreId) {
    record(format!("stop {}", core.0));
}

fn task_ended() {
    TASK_ENDS.fetch_add(1, Ordering::SeqCst);
}

/// Reports more idle work during `IDLE_WINDOW` after its first call, and counts the calls meanwhile.
fn idle() -> bool {
    let now = Instant::now();
    let mut calls = IDLE_CALLS[core_id().0 as usize].lock().unwrap_or_else(PoisonError::into_inner);
    let first = *calls.0.get_or_insert(now);
    if now.duration_since(first) >= IDLE_WINDOW {
        return false;
    }
    calls.1 += 1;
    true
}

async fn core_main(core: CoreId) -> i32 {
    record(format!("main {}", core.0));
    FAREWELL.set(Some(Farewell));
    let index = core.0 as usize;
    for _ in 0..TASKS_PER_CORE {
        spawn(async move {
            let _ = rt_engine::engine::core::sleep::sleep_steady(TASK_SLEEP).await;
            TASKS_DONE[index].fetch_add(1, Ordering::SeqCst);
        });
    }
    // The core goes idle while the tasks sleep, until they all ended and the idle window is over.
    while TASKS_DONE[index].load(Ordering::SeqCst) < TASKS_PER_CORE {
        let _ = rt_engine::engine::core::sleep::sleep_steady(TASK_SLEEP).await;
    }
    let _ = rt_engine::engine::core::sleep::sleep_steady(IDLE_WINDOW + IDLE_WINDOW).await;
    0
}

fn run_case() -> i32 {
    on_core_start(started);
    on_core_stop(stopped);
    on_task_end(task_ended);
    on_idle(idle);
    let runtime = Runtime::builder().cores(2).memory_per_core(256 << 20).build().expect("build");
    let code = runtime.run(core_main);
    let events = EVENTS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for event in &events {
        println!("{event}");
    }
    println!("task ends {}", TASK_ENDS.load(Ordering::SeqCst));
    for (core, calls) in IDLE_CALLS.iter().enumerate() {
        println!("idle calls {core} {}", calls.lock().unwrap_or_else(PoisonError::into_inner).1);
    }
    code
}

/// The position of `event` in `lines`.
fn position(lines: &[&str], event: &str) -> Option<usize> {
    lines.iter().position(|line| *line == event)
}

fn check(output: &str) -> Result<(), String> {
    let lines: Vec<&str> = output.lines().collect();
    for core in 0..2 {
        let start = position(&lines, &format!("start {core}")).ok_or(format!("no start on core {core}"))?;
        let main = position(&lines, &format!("main {core}")).ok_or(format!("no main on core {core}"))?;
        let stop = position(&lines, &format!("stop {core}")).ok_or(format!("no stop on core {core}"))?;
        if !(start < main && main < stop) {
            return Err(format!("core {core}: start at {start}, main at {main}, stop at {stop}"));
        }
        let once = |what: &str| lines.iter().filter(|line| **line == format!("{what} {core}")).count() == 1;
        if !once("start") || !once("stop") {
            return Err(format!("core {core} ran a hook more than once"));
        }
    }
    if !lines.contains(&format!("task ends {}", 2 * TASKS_PER_CORE).as_str()) {
        return Err(format!("expected {} task ends", 2 * TASKS_PER_CORE));
    }
    for core in 0..2 {
        let calls = lines
            .iter()
            .find_map(|line| line.strip_prefix(format!("idle calls {core} ").as_str()))
            .and_then(|n| n.parse::<u32>().ok())
            .ok_or(format!("no idle calls of core {core}"))?;
        if calls < IDLE_MIN_CALLS {
            return Err(format!("core {core}: {calls} idle calls with work: it slept"));
        }
    }
    Ok(())
}

fn run_all() -> i32 {
    let output = Command::new(std::env::current_exe().expect("this program"))
        .env(CASE_VAR, "hooks")
        .output()
        .expect("the case runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    match (output.status.success(), check(&stdout)) {
        (true, Ok(())) => 0,
        (success, result) => {
            eprintln!("failed: exit ok {success}, {result:?}\n{stdout}");
            1
        }
    }
}

pub(crate) fn main() {
    let code = if std::env::var(CASE_VAR).is_ok() { run_case() } else { run_all() };
    std::process::exit(code);
}
