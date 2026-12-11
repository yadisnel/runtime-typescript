//! Entry point of the `fair_queue_perf` program in `benches/fair_queue_perf.rs`. The engine runs on Linux
//! only; on other targets this is an empty program.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../fair_queue_perf.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
