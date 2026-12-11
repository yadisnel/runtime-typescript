//! Entry point of the `future_util_perf` program in `benches/future_util_perf.rs`. The engine runs on Linux
//! only; on other targets this is an empty program.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../future_util_perf.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
