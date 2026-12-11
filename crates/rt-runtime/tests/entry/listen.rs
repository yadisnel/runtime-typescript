//! Entry point of the `listen` test program in `tests/listen.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../listen.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
