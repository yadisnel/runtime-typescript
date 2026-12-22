//! Entry point of the `memory` test program in `tests/memory.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../memory.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
