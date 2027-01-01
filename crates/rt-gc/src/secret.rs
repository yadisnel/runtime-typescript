//! Objects with secrets: their memory is overwritten with zeros when it is freed, so that no key stays in
//! memory that something else will read.

use std::ptr::NonNull;

use crate::arena::Arena;
use crate::header::{Flags, Region};
use crate::heap::{Heap, with_cell};
use crate::object::{header, set_header};

/// Writes zeros in the `len` bytes from `start`.
///
/// # Safety
///
/// They are writable memory that nothing else reads or writes meanwhile.
pub(crate) unsafe fn wipe(start: NonNull<u8>, len: usize) {
    // SAFETY: the caller's contract.
    unsafe { start.write_bytes(0, len) };
    // The compiler takes the zeros as read, so it cannot leave them out.
    std::hint::black_box(start);
}

impl Heap {
    /// Whether the memory of `object` is overwritten when it is freed, as [`Heap::mark_secret`] says; for one of an
    /// arena, whether that of its arena is.
    ///
    /// # Safety
    ///
    /// `object` is a live object of this core.
    #[must_use]
    pub unsafe fn is_secret(object: NonNull<u8>) -> bool {
        // SAFETY: the caller's contract.
        let of_object = unsafe { header(object) };
        match of_object.region() {
            Region::Heap => of_object.has(Flags::SECRET),
            Region::Arena => Arena::has_secret(object.as_ptr()),
            Region::ReadOnly | Region::Stack => false,
        }
    }

    /// Marks `object`: its memory is zero from the moment the collector frees it, its arena ends or the core stops. One
    /// in read-only memory or in the frame of a function stays as it is.
    ///
    /// # Safety
    ///
    /// `object` is a live object of this core.
    pub unsafe fn mark_secret(object: NonNull<u8>) {
        // SAFETY: the caller's contract.
        let of_object = unsafe { header(object) };
        match of_object.region() {
            Region::Heap => {
                // SAFETY: the caller's contract; an object of the heap is writable.
                unsafe { set_header(object, of_object.with(Flags::SECRET)) };
                with_cell(|cell| cell.collector.borrow_mut().space.has_secrets = true);
            }
            // An arena is given back whole, and nobody reads the headers of its objects then.
            Region::Arena => Arena::keep_secret(object.as_ptr()),
            Region::ReadOnly | Region::Stack => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::kind;

    #[test]
    fn a_core_that_stops_erases_its_secrets_and_nothing_else() {
        Heap::init_core(0, 64 << 20);
        let objects = [Heap::alloc(kind::RAW, 64), Heap::alloc(kind::RAW, 64)];
        // SAFETY: the two objects are alive: nothing collects before the last read.
        let read = unsafe {
            for object in objects {
                object.add(16).write_bytes(7, 48);
            }
            Heap::mark_secret(objects[0]);
            // What `Space::clear` does before it gives the memory back, after which it cannot be read.
            with_cell(|cell| cell.collector.borrow().space.wipe_secrets());
            objects.map(|object| object.add(16).cast::<[u8; 48]>().read())
        };
        assert_eq!(read, [[0; 48], [7; 48]]);
        assert_eq!(Heap::limit(), 64 << 20);
        Heap::drop_core();
    }
}
