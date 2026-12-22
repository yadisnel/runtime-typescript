//! The roots of the heap (FR-004): the stack in use, the handles of native code, and what the sources registered for
//! the core report: the stacks of parked tasks, the module bindings, and the microtask and timer queues. The state
//! structs of suspended functions are heap or arena objects that those queues and the promises point to.

use std::marker::PhantomData;
use std::ptr::NonNull;

use crate::conservative::mark_words;
use crate::mark::{Marker, Slot};
use crate::space::Space;

/// A function that reports roots of the current core. It runs inside a collection, so it must not allocate in the
/// heap nor call any other function of [`Heap`](crate::heap::Heap).
pub type RootSource = fn(&mut Roots<'_>);

/// What a [`RootSource`] reports to.
#[derive(Debug)]
pub struct Roots<'a> {
    pub(crate) marker: &'a mut Marker,
    pub(crate) space: &'a Space,
}

impl Roots<'_> {
    /// An object to keep alive.
    ///
    /// # Safety
    ///
    /// `object` is the start of a live object.
    pub unsafe fn object(&mut self, object: NonNull<u8>) {
        self.marker.mark(self.space, object);
    }

    /// The value of a variable of a pointer type: `null`, `undefined`, an inline `bigint` or an object.
    ///
    /// # Safety
    ///
    /// When `value` is the address of an object, the object is live.
    pub unsafe fn value(&mut self, value: *mut u8) {
        self.marker.mark_slot(self.space, Slot::Precise(value));
    }

    /// Memory of which nobody knows which words are pointers: the stack of a parked task, a native struct.
    ///
    /// # Safety
    ///
    /// The aligned words from `start` up to `end` are readable memory of this thread.
    pub unsafe fn words(&mut self, start: *const u8, end: *const u8) {
        // SAFETY: the caller's contract.
        unsafe { mark_words(self.marker, self.space, start, end) };
    }
}

/// The objects native code holds.
#[derive(Debug, Default)]
pub(crate) struct Handles {
    slots: Vec<Option<NonNull<u8>>>,
    free: Vec<usize>,
}

impl Handles {
    pub(crate) fn add(&mut self, object: NonNull<u8>) -> usize {
        let at = self.free.pop().unwrap_or_else(|| {
            self.slots.push(None);
            self.slots.len() - 1
        });
        self.slots[at] = Some(object);
        at
    }

    pub(crate) fn remove(&mut self, at: usize) {
        self.slots[at] = None;
        self.free.push(at);
    }

    pub(crate) fn objects(&self) -> impl Iterator<Item = NonNull<u8>> {
        self.slots.iter().flatten().copied()
    }
}

/// Keeps an object of the core's heap alive until it is dropped.
#[derive(Debug)]
pub struct RootHandle {
    pub(crate) object: NonNull<u8>,
    /// Its place in the list of handles, when the object is of the heap.
    pub(crate) at: Option<usize>,
    /// The handle belongs to the core that made it.
    pub(crate) core: PhantomData<*const ()>,
}

impl RootHandle {
    /// The object.
    #[must_use]
    pub fn object(&self) -> NonNull<u8> {
        self.object
    }
}
