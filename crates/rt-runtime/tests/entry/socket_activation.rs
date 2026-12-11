//! Entry point of the `socket_activation` test program in `tests/socket_activation.rs`, which runs on Linux only; on other targets this is
//! an empty program.

#[cfg(target_os = "linux")]
#[path = "../socket_activation.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
