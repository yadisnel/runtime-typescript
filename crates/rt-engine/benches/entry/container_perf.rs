//! Entry point of the `container_perf` program in `benches/container_perf.rs`. The engine runs on Linux
//! only; on other targets this is an empty program.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../container_perf.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
