//! Entry point of the `engine_allocator` test program in `tests/engine_allocator.rs`, which runs on Linux only; on other
//! targets this is an empty program.

#[cfg(target_os = "linux")]
#[path = "../engine_allocator.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
