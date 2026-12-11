//! Runs the `unwind_count` program of `examples/unwind_count.rs` as a test with glibc: a panic
//! caught on a reactor thread adds one to the reactor's count of unwinds. One engine per process,
//! so the program is the test (`harness = false`); `tests/static_musl.rs` runs the same program as
//! a static musl executable.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../../examples/unwind_count.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
