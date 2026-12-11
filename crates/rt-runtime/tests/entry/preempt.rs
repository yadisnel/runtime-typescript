//! Entry point of the `preempt` test program in `tests/preempt.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../preempt.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
