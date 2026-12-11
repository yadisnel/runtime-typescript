//! Entry point of the `handover_load` test program in `tests/handover_load.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../handover_load.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
