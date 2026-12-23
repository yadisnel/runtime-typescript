//! Entry point of the `turns` test program in `tests/turns.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../turns.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
