//! Yielding from synchronous code (009 FR-012). The engine says when, through `rt_need_preempt` (D-057), and the runtime
//! says how: it switches from the stack of the task to the reactor's and back.

use std::sync::OnceLock;

/// The function that gives the core to the reactor and returns when the task's turn comes again.
static YIELD: OnceLock<fn()> = OnceLock::new();

/// Sets the function that yields, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_yield(f: fn()) {
    assert!(YIELD.set(f).is_ok(), "the yield function is set twice");
}

/// Yields. Without a function there is no reactor to go to, and the task goes on.
pub(crate) fn yield_now() {
    if let Some(f) = YIELD.get() {
        f();
    }
}
