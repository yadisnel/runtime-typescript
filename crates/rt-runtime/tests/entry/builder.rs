//! Entry point of the `builder` test program in `tests/builder.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../builder.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
