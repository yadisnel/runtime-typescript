//! Entry point of the `unwind_count` program in `examples/unwind_count.rs`. The engine runs on
//! Linux only; on other targets this is an empty program.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../unwind_count.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
