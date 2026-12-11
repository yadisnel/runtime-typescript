//! Entry point of the `handover` test program in `tests/handover.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../handover.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
