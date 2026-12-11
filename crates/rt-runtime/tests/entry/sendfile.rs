//! Entry point of the `sendfile` test program in `tests/sendfile.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../sendfile.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
