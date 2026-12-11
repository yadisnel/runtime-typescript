//! Entry point of the `blocking` test program in `tests/blocking.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../blocking.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
