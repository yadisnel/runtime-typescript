//! The memory a core may use (FR-002). It comes from the global allocator, which in an rt executable is the engine's
//! per-core allocator (002 FR-006): it serves the core from memory of its own NUMA node.

use std::alloc::Layout;
use std::cell::Cell;
use std::ptr::NonNull;

/// The limit of a core and what its heap and arenas took of it.
#[derive(Debug)]
pub struct Memory {
    limit: usize,
    used: Cell<usize>,
}

impl Memory {
    /// A core that may take `limit` bytes.
    #[must_use]
    pub const fn new(limit: usize) -> Self {
        Self { limit, used: Cell::new(0) }
    }

    /// The bytes that it may take.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The bytes taken.
    #[must_use]
    pub fn used(&self) -> usize {
        self.used.get()
    }

    /// Takes memory for `layout`, whose size is not 0; its bytes are not initialized. `None` past the limit or when
    /// the allocator has none.
    #[must_use]
    pub fn take(&self, layout: Layout) -> Option<NonNull<u8>> {
        debug_assert!(layout.size() > 0);
        let used = self.used.get().checked_add(layout.size()).filter(|used| *used <= self.limit)?;
        // SAFETY: the size is not 0.
        let memory = NonNull::new(unsafe { std::alloc::alloc(layout) })?;
        self.used.set(used);
        Some(memory)
    }

    /// Gives memory back.
    ///
    /// # Safety
    ///
    /// `memory` came from `take` with this `layout`, and nothing uses it any more.
    pub unsafe fn give(&self, memory: NonNull<u8>, layout: Layout) {
        // SAFETY: the caller's contract.
        unsafe { std::alloc::dealloc(memory.as_ptr(), layout) };
        self.used.set(self.used.get() - layout.size());
    }
}
