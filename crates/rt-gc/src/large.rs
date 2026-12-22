//! Objects over 8 KiB (FR-003): each one has a run of pages of its own, in a shared segment while it fits in 1 MiB and
//! in a segment of its own size past that.

use std::ptr::NonNull;

use crate::memory::Memory;
use crate::run::LARGE;
use crate::space::{PAGE, Space};

impl Space {
    /// Takes the memory of a large object, not cleared; gives it with its bytes. `None` without memory.
    pub(crate) fn take_large(&mut self, size: usize, memory: &Memory) -> Option<(NonNull<u8>, usize)> {
        self.sweep_large(memory);
        let pages = size.div_ceil(PAGE);
        let cell = pages.checked_mul(PAGE)?;
        let id = self.new_run(cell, 1, pages, LARGE, memory)?;
        let object = self.take_from(id)?;
        self.note_large(id);
        Some((object, cell))
    }
}
