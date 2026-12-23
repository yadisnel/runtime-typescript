//! The check of the heap (FR-014): after a mark, every pointer field of a live object must hold `null`, `undefined`,
//! an inline `bigint`, a read-only object or the start of a live object of this heap.

use std::fmt;
use std::ptr::NonNull;

use crate::header::Region;
use crate::mark::{Marker, Slot, each_slot};
use crate::object::{header, is_object, kind};
use crate::space::Space;
use crate::type_info::Types;
use crate::weak;

/// What is wrong with a pointer field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    /// It points into an arena.
    Arena,
    /// It points to an object the collection did not reach.
    Dead,
    /// It points inside an object, or to a free cell.
    NoObject,
}

/// The first wrong field of a heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeapError {
    object: NonNull<u8>,
    type_id: u32,
    offset: usize,
    value: *mut u8,
    problem: Problem,
}

impl fmt::Display for HeapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { object, type_id, offset, value, problem } = self;
        let problem = match problem {
            Problem::Arena => "an arena",
            Problem::Dead => "a dead object",
            Problem::NoObject => "no object",
        };
        write!(f, "rt: the heap is damaged: object {object:p} of type {type_id} holds at byte {offset} {value:p}, ")?;
        write!(f, "a pointer to {problem}")
    }
}

/// The problem of a value read from a pointer field, if any.
fn problem_of(marker: &Marker, space: &Space, in_arena: &dyn Fn(usize) -> bool, value: *mut u8) -> Option<Problem> {
    let target = NonNull::new(value).filter(|value| is_object(value.addr().get()))?;
    if in_arena(target.addr().get()) {
        return Some(Problem::Arena);
    }
    // Memory that is not of the heap is that of a read-only object.
    space.run_at(target.addr().get())?;
    if space.find(target.addr().get()) != Some(target) {
        return Some(Problem::NoObject);
    }
    // SAFETY: `find` gave this object of the heap.
    let header = unsafe { header(target) };
    (header.region() == Region::Heap && !marker.is_live(header)).then_some(Problem::Dead)
}

/// Checks every live object.
pub(crate) fn check(
    marker: &Marker,
    space: &Space,
    types: &Types,
    in_arena: &dyn Fn(usize) -> bool,
) -> Result<(), HeapError> {
    let mut error = None;
    for run in space.runs() {
        run.each_object(|object, header| {
            if !marker.is_live(header) || error.is_some() {
                return;
            }
            let mut look = |offset, slot| {
                let Slot::Precise(value) = slot else { return };
                if let Some(problem) = problem_of(marker, space, in_arena, value) {
                    error.get_or_insert(HeapError { object, type_id: header.type_id(), offset, value, problem });
                }
            };
            // SAFETY: a live object, whose cell was initialized whole.
            unsafe { each_slot(types, object, header, (0, run.cell), &mut look) };
            if header.type_id() == kind::WEAK_CELL {
                for (offset, value) in weak::unlisted(object) {
                    look(offset, Slot::Precise(value));
                }
            }
        });
    }
    error.map_or(Ok(()), Err)
}
