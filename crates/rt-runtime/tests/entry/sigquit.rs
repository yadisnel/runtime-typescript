//! Entry point of the `sigquit` test program in `tests/sigquit.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../sigquit.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
