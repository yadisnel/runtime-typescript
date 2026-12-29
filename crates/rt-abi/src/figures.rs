//! What the engine of a core says of itself for the metrics of 053. The runtime gives it, and native code reads it here.

use std::sync::OnceLock;

/// The figures of the engine of a core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Engine {
    /// The number of the core.
    pub core: u32,
    /// Whether the core has a CPU of its own.
    pub is_pinned: bool,
    /// How many tasks it has run.
    pub tasks: u64,
    /// How many times a task held it for longer than the time of the stall detector.
    pub stalls: u64,
    /// The blocking calls that wait for a thread. They are of the whole program, and only core 0 says them.
    pub blocking: u64,
}

static SOURCE: OnceLock<fn() -> Engine> = OnceLock::new();

/// Sets what reads the figures of the current core, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_source(source: fn() -> Engine) {
    assert!(SOURCE.set(source).is_ok(), "the source of the figures is set twice");
}

/// The figures of the current core: all zero without a runtime.
#[must_use]
pub fn current() -> Engine {
    SOURCE.get().map(|source| source()).unwrap_or_default()
}
