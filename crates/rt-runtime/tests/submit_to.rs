//! `submit_to` (002 FR-007) across 16 cores, or every CPU this process may use when it has fewer (the engine starts no
//! more cores than CPUs): every core sends a call to each core at once, each call runs on its target core, and its
//! result comes back to the core that sent it. A call to a core the runtime does not have ends
//! the process with the panic's message. One engine per process: each case runs in a child (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use std::process::Command;

use rt_runtime::{CoreId, Runtime, core_count, core_id, submit_to};

const CASE_VAR: &str = "RT_SUBMIT_CASE";
const CORES: u32 = 16;

/// The cores the runtime starts: 16, or the CPUs of this process when it has fewer. Read before the runtime starts:
/// on a core the thread is pinned to one CPU.
fn cores() -> u32 {
    let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    CORES.min(u32::try_from(cpus).unwrap_or(CORES))
}

/// Sends one call to every core at once; each answers with the core it ran on.
async fn ask_every_core() -> Result<(), String> {
    let me = core_id();
    let calls: Vec<_> = (0..core_count()).map(|core| submit_to(CoreId(core), || core_id().0)).collect();
    for (target, call) in calls.into_iter().enumerate() {
        let ran_on = call.await;
        if ran_on as usize != target {
            return Err(format!("{me}: the call to core {target} ran on core {ran_on}"));
        }
        if core_id() != me {
            return Err(format!("the answer of core {target} came back on {} instead of {me}", core_id()));
        }
    }
    Ok(())
}

fn run_case(name: &str) -> i32 {
    let cores = cores();
    let runtime = Runtime::builder().cores(cores).memory_per_core(64 << 20).build().expect("build");
    match name {
        "every-core" => runtime.run(|_: CoreId| async {
            match ask_every_core().await {
                Ok(()) => 0,
                Err(reason) => {
                    println!("failure: {reason}");
                    1
                }
            }
        }),
        "missing-core" => runtime.run(move |core: CoreId| async move {
            if core.0 == 0 {
                let _ = submit_to(CoreId(cores), || 0).await;
            }
            0
        }),
        _ => 100,
    }
}

fn run_all() -> i32 {
    let exe = std::env::current_exe().expect("this program");
    let mut failures = Vec::new();
    let every = Command::new(&exe).env(CASE_VAR, "every-core").output().expect("the case runs");
    if !every.status.success() {
        failures.push(format!("every-core: {}, {}", every.status, String::from_utf8_lossy(&every.stdout)));
    }
    let missing = Command::new(&exe).env(CASE_VAR, "missing-core").output().expect("the case runs");
    let stderr = String::from_utf8_lossy(&missing.stderr);
    let message = format!("core {0} is not a core of the runtime, which has {0}", cores());
    if missing.status.code() != Some(101) || !stderr.contains(&message) {
        failures.push(format!("missing-core: {}, {stderr}", missing.status));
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
