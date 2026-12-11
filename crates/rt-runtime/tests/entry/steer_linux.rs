//! Entry point of the `steer_linux` test program in `tests/steer_linux.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../steer_linux.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
