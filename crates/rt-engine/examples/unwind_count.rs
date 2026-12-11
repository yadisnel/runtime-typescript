//! Panics and catches the panic on a reactor thread, then checks that the reactor counted one
//! unwind (the `exceptions` metric) and exits 0, or 1 with the count it read. The unwind is counted
//! by the `_Unwind_RaiseException` override with glibc and by the engine's panic hook in a static
//! musl executable, where nothing can be intercepted.

#![cfg(target_os = "linux")]

use rt_engine::engine::core::app_template::{AppTemplate, Config};
use rt_engine::engine::core::exception_hacks::thrown_exceptions;
use rt_engine::engine::core::future::make_ready_future;

pub(crate) fn main() {
    let mut app = AppTemplate::new(Config::default());
    let code = app.run_with_exit_code(std::env::args().collect(), || {
        let before = thrown_exceptions();
        let caught = std::panic::catch_unwind(|| panic!("unwind_count: planned panic"));
        let counted = thrown_exceptions() - before;
        println!("unwinds counted: {counted}");
        assert!(caught.is_err(), "the panic unwound");
        make_ready_future(if counted == 1 { 0 } else { 1 })
    });
    std::process::exit(code);
}
