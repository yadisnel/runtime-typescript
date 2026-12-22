//! What the tests of the heap share: a core that ends with its test, and typed access to the fields of an object.

use std::ptr::NonNull;

use rt_gc::{GcParams, Heap};

/// The heap of the test's thread.
pub struct Core;

impl Core {
    pub fn start(limit: usize, params: GcParams) -> Self {
        Heap::init_core_with(0, limit, params);
        Self
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        Heap::drop_core();
    }
}

/// The parameters of a heap that checks itself at every collection.
pub fn verified() -> GcParams {
    GcParams { verify: true, ..GcParams::default() }
}

/// Reads the word at `offset` of a live object.
pub fn load<T: Copy>(object: NonNull<u8>, offset: usize) -> T {
    // SAFETY: the tests read fields inside objects they keep alive.
    unsafe { object.cast::<T>().byte_add(offset).read() }
}

/// Writes a field that holds no pointer, or fills a new object.
pub fn put<T: Copy>(object: NonNull<u8>, offset: usize, value: T) {
    // SAFETY: as in `load`.
    unsafe { object.cast::<T>().byte_add(offset).write(value) }
}
