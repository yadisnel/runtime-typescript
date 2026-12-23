//! Yielding from synchronous code (009 FR-012). The engine says when, through `rt_need_preempt` (D-057), and the runtime
//! says how: it switches from the stack of the turn to the one of the reactor and back.

use std::sync::OnceLock;

use crate::turns;

/// The function that gives the core to the reactor and returns when the turn has it again.
static YIELD: OnceLock<fn()> = OnceLock::new();

/// Sets the function that yields, before the cores start. It is called with the turn parked.
///
/// # Panics
///
/// When it is set already.
pub fn set_yield(f: fn()) {
    assert!(YIELD.set(f).is_ok(), "the yield function is set twice");
}

/// Parks the running turn. Without a function there is no reactor to go to, and the turn goes on.
pub(crate) fn yield_now() {
    if let Some(f) = YIELD.get() {
        turns::park(f);
    }
}
