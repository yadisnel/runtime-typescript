//! Stores through the write barrier, for the tests of the collector.

use std::ptr::NonNull;

use rt_gc::generations::write_barrier;

/// Stores a pointer as compiled code does: the barrier, then the store.
pub fn store(object: NonNull<u8>, offset: usize, value: *mut u8) {
    let field = object.as_ptr().wrapping_add(offset);
    // SAFETY: live objects and a field of the first one.
    unsafe { write_barrier(object, field, value) }.expect("no arena pointer");
    // SAFETY: as above.
    unsafe { object.cast::<*mut u8>().byte_add(offset).write(value) };
}
