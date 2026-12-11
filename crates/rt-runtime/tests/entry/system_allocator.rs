//! Entry point of the `system_allocator` test program in `tests/system_allocator.rs`, which runs on Linux only; on other
//! targets this is an empty program.

#[cfg(target_os = "linux")]
#[path = "../system_allocator.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
