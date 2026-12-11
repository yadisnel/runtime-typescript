//! A program that invokes `use_engine_allocator!` allocates from the engine's per-core memory on its
//! cores (002 FR-006). One engine per process: the program is the test (`harness = false`).

#![cfg(target_os = "linux")]

rt_runtime::use_engine_allocator!();

use rt_engine::engine::core::memory::is_engine_memory;
use rt_runtime::Runtime;

pub(crate) fn main() {
    if !rt_engine::engine::core::memory::engine_allocator_in_use() {
        eprintln!("the macro did not install the engine's allocator");
        std::process::exit(1);
    }
    let code = Runtime::builder().cores(1).memory_per_core(256 << 20).build().expect("build").run(|_| async {
        let boxed = Box::new([7u8; 64]);
        let engine = is_engine_memory(boxed.as_ptr().cast());
        println!("a Box on a core is engine memory: {engine}");
        i32::from(!engine)
    });
    std::process::exit(code);
}
