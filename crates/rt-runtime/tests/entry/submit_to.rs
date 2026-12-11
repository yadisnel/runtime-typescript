//! Entry point of the `submit_to` test program in `tests/submit_to.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../submit_to.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
