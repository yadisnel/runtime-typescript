//! The write barrier (FR-007, FR-016): what every store of a pointer into a heap object runs. It finds the old objects
//! that point to young ones, tells a mark under way what the program stored, and stops an arena pointer from entering
//! the heap.

use std::fmt;
use std::ptr::NonNull;

pub(crate) use crate::cards::DirtyCards;
use crate::core_ctx;
use crate::header::{Flags, Header, Region};
use crate::heap::with_cell;
use crate::object::{header, is_object};

/// A pointer to an arena object was about to be stored in a heap object, which could outlive the arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArenaStore {
    /// The type of the heap object.
    pub object_type: u32,
    /// The type of the arena object.
    pub value_type: u32,
}

impl fmt::Display for ArenaStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { object_type, value_type } = self;
        write!(f, "rt: arena pointer stored in heap: an object of type {value_type} in one of type {object_type}")
    }
}

impl std::error::Error for ArenaStore {}

/// Runs before `value` is stored at `field` of `object`; it does not store it.
///
/// The stores that fill a new object need no barrier until the next call that may collect.
///
/// # Errors
///
/// [`ArenaStore`] when `value` is in an arena and `object` in the heap: the store must not happen.
///
/// # Safety
///
/// `object` is a live object and `field` an address in it, or in its element buffer when it is an array. `value` is
/// `null`, `undefined`, an inline `bigint` or the start of a live object.
#[inline]
pub unsafe fn write_barrier(object: NonNull<u8>, field: *const u8, value: *mut u8) -> Result<(), ArenaStore> {
    let Some(value) = NonNull::new(value).filter(|value| is_object(value.addr().get())) else { return Ok(()) };
    // SAFETY: the caller gives two live objects.
    let (owner, stored) = unsafe { (header(object), header(value)) };
    if owner.region() != Region::Heap {
        return Ok(());
    }
    let (low, span, marking) = core_ctx::with(|c| (c.arena_lo.get(), c.arena_span.get(), c.marking.get()));
    // Heap segments can lie between two arena blocks, so a hit of the range is confirmed with the header.
    if value.addr().get().wrapping_sub(low) < span && stored.region() == Region::Arena {
        return Err(ArenaStore { object_type: owner.type_id(), value_type: stored.type_id() });
    }
    if stored.region() == Region::Heap {
        note_store(owner, field, value, stored, marking != 0);
    }
    Ok(())
}

/// [`write_barrier`] for a value that may not be a pointer, such as the payload of a general union whose tag nobody
/// looked at: it looks the value up in the memory of the core instead of reading its header.
///
/// # Errors
///
/// [`ArenaStore`] as for [`write_barrier`]; the type of the arena object is not known, and is given as 0.
///
/// # Safety
///
/// `object` is a live object and `field` an address in it.
pub unsafe fn write_barrier_ambiguous(object: NonNull<u8>, field: *const u8, value: usize) -> Result<(), ArenaStore> {
    // SAFETY: the caller gives a live object.
    let owner = unsafe { header(object) };
    if owner.region() != Region::Heap || !is_object(value) {
        return Ok(());
    }
    with_cell(|cell| {
        if cell.pool.borrow().contains(value) {
            return Err(ArenaStore { object_type: owner.type_id(), value_type: 0 });
        }
        let collector = &mut *cell.collector.borrow_mut();
        if core_ctx::with(core_ctx::CoreContext::is_marking) {
            collector.marker.mark_ambiguous(&collector.space, value);
        } else if owner.has(Flags::OLD | Flags::MARK) {
            collector.cards.add(&mut collector.space, field.addr());
        }
        Ok(())
    })
}

/// The collector's side of a store of one heap object in another.
fn note_store(owner: Header, field: *const u8, value: NonNull<u8>, stored: Header, marking: bool) {
    let old = Flags::OLD | Flags::MARK;
    if marking {
        with_cell(|cell| {
            let collector = &mut *cell.collector.borrow_mut();
            collector.marker.mark(&collector.space, value);
        });
    } else if owner.has(old) && !stored.has(old) {
        with_cell(|cell| {
            let collector = &mut *cell.collector.borrow_mut();
            collector.cards.add(&mut collector.space, field.addr());
        });
    }
}
