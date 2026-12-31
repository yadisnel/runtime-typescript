//! Whether a debugger traces the process, which a `debugger` statement asks before it stops. The runtime reads it from
//! the system.

use std::sync::OnceLock;

/// The function that says whether something traces the process now.
static TRACED: OnceLock<fn() -> bool> = OnceLock::new();

/// Sets the function that knows it, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_traced(traced: fn() -> bool) {
    assert!(TRACED.set(traced).is_ok(), "the tracer is set twice");
}

/// Whether a debugger traces the process now. In one that did not start the runtime, none does.
pub(crate) fn is_attached() -> bool {
    TRACED.get().is_some_and(|traced| traced())
}
