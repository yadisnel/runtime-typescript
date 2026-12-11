//! The smallest application: starts the reactors, logs "Hello world!" and exits.
//!
//! It is also the smoke test of the build: it links the whole runtime (reactor, smp, the C
//! libraries) and starts and stops the reactors.

#![cfg(target_os = "linux")]

use std::sync::LazyLock;

use rt_engine::engine::core::app_template::{AppTemplate, Config};
use rt_engine::engine::core::future::make_ready_future;
use rt_engine::engine::util::log::Logger;
use rt_engine::log_info;

/// The application's logger, named `app`.
static APPLOG: LazyLock<std::pin::Pin<Box<Logger>>> = LazyLock::new(|| match Logger::new("app") {
    Ok(l) => l,
    // The name is registered once, by this static; a clash is a programming error.
    Err(e) => panic!("logger `app` registered twice: {e}"),
});

pub(crate) fn main() {
    let mut app = AppTemplate::new(Config::default());
    let code = app.run(std::env::args().collect(), || {
        log_info!(APPLOG, "Hello world!");
        make_ready_future(())
    });
    std::process::exit(code);
}
