//! Entry point of the test program in `tests/linux.rs`, which runs on Linux only; on other targets this is an empty
//! program.

#[cfg(target_os = "linux")]
#[path = "../linux.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
