//! Entry point of the `echo` program in `examples/echo.rs`. The engine runs on
//! Linux only; on other targets this is an empty program.

rt_engine::use_engine_allocator!();

#[cfg(target_os = "linux")]
#[path = "../echo.rs"]
mod program;

fn main() {
    #[cfg(target_os = "linux")]
    program::main();
}
