//! A core that runs compiled code, for the tests of the entry points.

use rt_abi::{start_core, stop_core};
use rt_gc::{GcParams, Heap};

/// The core of the test's thread: a heap that checks itself at every collection, and the state of `rt-abi`.
pub struct Core;

impl Core {
    pub fn start() -> Self {
        Self::with(64 << 20, GcParams::default())
    }

    pub fn with(limit: usize, params: GcParams) -> Self {
        Heap::init_core_with(0, limit, GcParams { verify: true, ..params });
        start_core();
        Self
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        stop_core();
        Heap::drop_core();
    }
}
