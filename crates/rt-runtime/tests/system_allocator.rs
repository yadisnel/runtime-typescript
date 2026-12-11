//! A program that does not invoke `use_engine_allocator!` keeps the system allocator (002 FR-006): its allocations are
//! not engine memory, and `Runtime::run` refuses to start the cores with code 70 and a message, instead of failing later
//! when memory of one allocator reaches the other. The program is the test (`harness = false`).

#![cfg(target_os = "linux")]

use rt_engine::engine::core::memory::{engine_allocator_in_use, is_engine_memory};
use rt_runtime::Runtime;

pub(crate) fn main() {
    let boxed = Box::new([7u8; 64]);
    let mut failures = Vec::new();
    if is_engine_memory(boxed.as_ptr().cast()) || engine_allocator_in_use() {
        failures.push("the program allocates from the engine without the macro");
    }
    let code = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build").run(|_| async { 0 });
    if code != 70 {
        failures.push("run started the cores without the engine's allocator");
    }
    if failures.is_empty() {
        std::process::exit(0);
    }
    eprintln!("failed: {failures:?}");
    std::process::exit(1);
}
