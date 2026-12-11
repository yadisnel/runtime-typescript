//! Entry point of the `hooks` test program in `tests/hooks.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../hooks.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
