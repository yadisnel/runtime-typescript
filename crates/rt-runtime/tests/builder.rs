//! Real runtimes on Linux (contract api-rt-runtime.md): `Builder::build` reads the machine,
//! `Runtime::run` runs `main` on every core with its `core_id` and `core_count` and returns the first non-zero exit
//! code, the metric `rt_core_pinned` says whether each core is pinned, `RT_REACTOR` picks the backend, and `core_id`
//! panics outside a core. One engine per process: each case runs this program again with `RT_BUILDER_CASE` naming it
//! (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use rt_engine::engine::core::metrics::impl_::MetricValue;
use rt_engine::engine::core::metrics::impl_fns::get_values;
use rt_engine::engine::core::sendfile::USES_IO_URING;
use rt_runtime::{CoreId, ListenOptions, Runtime, core_count, core_id};

const CASE_VAR: &str = "RT_BUILDER_CASE";
const MIB: u64 = 1 << 20;

/// The cores that ran `main`, one bit each.
static RAN: AtomicU32 = AtomicU32::new(0);

/// The value of metric family `name` on the current core.
fn metric(name: &str) -> Option<f64> {
    let values = get_values();
    let copy = values.get_local().expect("read on this core");
    let metadata = copy.metadata.as_ref().expect("metadata");
    let i = metadata.iter().position(|f| f.mf.name.as_str() == name)?;
    copy.values[i].front().map(MetricValue::d)
}

fn runtime(cores: u32) -> rt_runtime::Builder {
    Runtime::builder().cores(cores).memory_per_core(256 * MIB)
}

/// Runs case `name` in this process and returns its exit code.
fn run_case(name: &str) -> i32 {
    match name {
        // Every core runs main with its own id and sees the core count.
        "every_core" => {
            let code = runtime(2).build().expect("build").run(|core: CoreId| async move {
                RAN.fetch_or(1 << core.0, Ordering::SeqCst);
                i32::from(core_id() != core || core_count() != 2)
            });
            if RAN.load(Ordering::SeqCst) == 0b11 { code } else { 20 }
        }
        // The first non-zero code wins.
        "first_non_zero" => {
            runtime(2).build().expect("build").run(|core: CoreId| async move { if core.0 == 1 { 3 } else { 0 } })
        }
        // A pinned core says so in rt_core_pinned; an unpinned one says 0.
        "pinned_metric" => {
            runtime(1).build().expect("build").run(|_| async { i32::from(metric("rt_core_pinned") != Some(1.0)) })
        }
        "unpinned_metric" => runtime(1)
            .pin(false)
            .build()
            .expect("build")
            .run(|_| async { i32::from(metric("rt_core_pinned") != Some(0.0)) }),
        // A task that holds its core past the stall threshold is reported with its stack, also when it does so before
        // its first await.
        "stall" => {
            runtime(1).stall_threshold(std::time::Duration::from_millis(50)).build().expect("build").run(|_| async {
                let from = std::time::Instant::now();
                while from.elapsed() < std::time::Duration::from_millis(300) {
                    std::hint::spin_loop();
                }
                0
            })
        }
        // The defaults of the machine start a runtime too.
        "defaults" => {
            let rt = Runtime::builder().cores(1).build().expect("build");
            assert!(rt.plan().memory_per_core > 0);
            rt.run(|_| async { 0 })
        }
        // The engine has the backend that RT_REACTOR asks for.
        "epoll" => {
            let rt = runtime(1).build().expect("build");
            rt.run(|_| async { i32::from(USES_IO_URING.load(Ordering::Relaxed)) })
        }
        // A program that listens twice.
        "listener" => runtime(1).build().expect("build").run(|_| async {
            let open = || rt_runtime::listen(([127, 0, 0, 1], 0).into(), ListenOptions::default());
            i32::from(open().is_err() || open().is_err())
        }),
        _ => 100,
    }
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let mut failures = Vec::new();
    for (name, expected) in
        [("every_core", 0), ("first_non_zero", 3), ("pinned_metric", 0), ("unpinned_metric", 0), ("defaults", 0)]
    {
        let status = Command::new(&exe).env(CASE_VAR, name).status().expect("runs");
        println!("case {name}: {status}");
        if status.code() != Some(expected) {
            failures.push(name.to_owned());
        }
    }
    // RT_CORES is read by build; an invalid value stops it before the engine starts.
    let out = Command::new(&exe).env(CASE_VAR, "rt_cores").env("RT_CORES", "lots").output().expect("runs");
    if out.status.code() != Some(0) {
        failures.push(format!("rt_cores: {}", String::from_utf8_lossy(&out.stderr)));
    }
    // RT_REACTOR forces the backend and the engine starts with it. A program that listens says so once; the others
    // write nothing of their own.
    for (name, times) in [("epoll", 0), ("listener", 1)] {
        let out = Command::new(&exe).env(CASE_VAR, name).env("RT_REACTOR", "epoll").output().expect("runs");
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let said = text.matches("reactor backend epoll: RT_REACTOR asks for it").count();
        if out.status.code() != Some(0) || said != times || (times == 0 && !text.is_empty()) {
            failures.push(format!("{name} with RT_REACTOR=epoll: {text}"));
        }
    }
    // The stall detector reports a core held for 300 ms with the stall threshold at 50 ms.
    let out = Command::new(&exe).env(CASE_VAR, "stall").output().expect("runs");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.code() != Some(0) || !text.contains("Reactor stalled for") || !text.contains("Backtrace") {
        failures.push(format!("stall: {text}"));
    }
    // core_id outside a core thread panics.
    if std::panic::catch_unwind(core_id).is_ok() {
        failures.push("core_id outside a core".to_owned());
    }
    if failures.is_empty() {
        0
    } else {
        eprintln!("failed: {failures:?}");
        1
    }
}

pub(crate) fn main() {
    let code = match std::env::var(CASE_VAR) {
        Ok(name) if name == "rt_cores" => {
            let err = Runtime::builder().build().err().map(|e| e.to_string()).unwrap_or_default();
            i32::from(!err.contains("RT_CORES is `lots`"))
        }
        Ok(name) => run_case(&name),
        Err(_) => run_all(),
    };
    std::process::exit(code);
}
