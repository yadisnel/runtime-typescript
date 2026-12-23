//! The entry points of weak cells (019 FR-005, 011 FR-011), and the functions they tell that a target died.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::ptr::NonNull;

use rt_gc::generations::ArenaStore;
use rt_gc::header::{Header, Region};
use rt_gc::object::{header, kind};
use rt_gc::weak::WeakCell;
use rt_gc::{Heap, RootHandle};

use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::{arena_store, memory_error};
use crate::microtasks;
use crate::unwind::throwing;

/// The target of a cell whose function has no environment: it never dies.
#[repr(align(16))]
struct Forever([u64; 2]);

static FOREVER: Forever = Forever([Header::immortal(kind::RAW).bits(), 0]);

/// The object of compiled code that holds the function to call when a target dies.
#[repr(C)]
struct Notice {
    header: Header,
    code: extern "C-unwind" fn(*mut u8),
    environment: *mut u8,
}

unsafe extern "C" fn weak_new(target: *mut u8, value: *mut u8, notice: *mut u8) -> *mut u8 {
    let target = NonNull::new(target).unwrap_or(NonNull::from(&FOREVER.0).cast());
    for given in [target.as_ptr(), value, notice].into_iter().filter_map(NonNull::new) {
        // SAFETY: the contract of `rt_weak_new`.
        let given = unsafe { header(given) };
        if given.region() == Region::Arena {
            arena_store(ArenaStore { object_type: kind::WEAK_CELL, value_type: given.type_id() });
        }
    }
    // SAFETY: the contract of `rt_weak_new`.
    or_throw(unsafe { Heap::weak_cell(target, value, notice) }, memory_error)
}

throwing! {
    /// A weak cell with the value `value`, which lives while `target` does. When `target` dies, the function that the
    /// object `notice` holds is called in a microtask, once for all the cells that have it; null calls none. A null
    /// `target` never dies.
    fn rt_weak_new(target: *mut u8, value: *mut u8, notice: *mut u8) -> *mut u8 = weak_new;
}

/// The value of a weak cell, or null when its target died.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_weak_value(cell: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    unsafe { object(cell).cast::<WeakCell>().as_ref() }.value
}

/// The same, and the target stays alive until the task and its microtasks end.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_weak_deref(cell: *mut u8) -> *mut u8 {
    // SAFETY: the contract of this function.
    let WeakCell { key, value, .. } = unsafe { object(cell).cast::<WeakCell>().as_ref() };
    if let Some(key) = NonNull::new(*key) {
        Heap::keep_for_job(key);
    }
    *value
}

/// Queues the functions of the targets that the collections found dead since the last call, and gives how many there
/// are. The runtime calls it between two tasks.
pub fn notify() -> usize {
    let notices = Heap::take_notices();
    for notice in notices.iter().map(RootHandle::object) {
        // SAFETY: a live object that `rt_weak_new` got as a notice. Its function takes the environment that is with it.
        unsafe {
            let Notice { code, environment, .. } = notice.cast::<Notice>().as_ref();
            microtasks::enqueue(*code, *environment);
        }
    }
    notices.len()
}

pub(crate) fn weak_entry_points() -> [EntryPoint; 3] {
    named![rt_weak_new, rt_weak_value, rt_weak_deref]
}
