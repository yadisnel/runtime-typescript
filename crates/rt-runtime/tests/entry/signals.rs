//! Entry point of the `signals` test program in `tests/signals.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../signals.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
