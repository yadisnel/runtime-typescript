//! Entry point of the `panic` test program in `tests/panic.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../panic.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
