//! Weak cells (FR-011): objects with a key, which they do not keep alive, and a value, which lives while the key and the
//! cell do. A mark that reaches a cell marks its value once it reaches its key; the cells whose key it does not reach are
//! emptied when it ends, before the finalizers bring any object back. `WeakMap`, `WeakSet`, `WeakRef` and
//! `FinalizationRegistry` (019 FR-005) are made of them.

use std::collections::{BTreeSet, HashMap};
use std::ptr::NonNull;

use crate::header::{Header, Region};
use crate::heap::{Heap, with_cell};
use crate::mark::{Marker, Slot};
use crate::object::{header, kind};
use crate::oom::OutOfMemory;
use crate::roots::RootHandle;
use crate::space::Space;

/// A weak cell. The table of types only has its notice: the collector knows the other two pointers.
#[derive(Debug)]
#[repr(C)]
pub struct WeakCell {
    /// The header, of kind [`kind::WEAK_CELL`].
    pub header: Header,
    /// The object that the cell does not keep alive; null once a collection found it dead.
    pub key: *mut u8,
    /// The object that lives as long as the key and the cell, or null.
    pub value: *mut u8,
    /// The object that [`Heap::take_notices`] gives when the key dies, or null. The cell keeps it alive.
    pub notice: *mut u8,
}

/// What a mark knows of the cells it reached.
#[derive(Debug, Default)]
pub(crate) struct WeakMark {
    /// Those whose key it had not reached when it read them.
    unsettled: Vec<NonNull<u8>>,
    /// The same by key, at the end of the mark, when reading a key settles its cells.
    waiting: HashMap<NonNull<u8>, Vec<NonNull<u8>>>,
    /// Whether the end of the mark is under way.
    is_ending: bool,
}

/// The objects that the weak cells of a core add to its roots.
#[derive(Debug, Default)]
pub(crate) struct WeakRoots {
    /// The notices of the cells that were emptied, each one once.
    notices: BTreeSet<NonNull<u8>>,
    /// What the running job read through a cell.
    kept: BTreeSet<NonNull<u8>>,
}

impl WeakRoots {
    pub(crate) fn objects(&self) -> impl Iterator<Item = NonNull<u8>> {
        self.notices.iter().chain(&self.kept).copied()
    }
}

/// Reads a cell that the collector reached.
fn read(cell: NonNull<u8>) -> WeakCell {
    // SAFETY: the callers give a live object of kind `WEAK_CELL`, which is initialized whole.
    unsafe { cell.cast::<WeakCell>().read() }
}

/// Where a cell holds its key and its value, and what it holds there, for the check of the heap.
pub(crate) fn unlisted(cell: NonNull<u8>) -> [(usize, *mut u8); 2] {
    let WeakCell { key, value, .. } = read(cell);
    [(std::mem::offset_of!(WeakCell, key), key), (std::mem::offset_of!(WeakCell, value), value)]
}

impl Marker {
    /// Reads `cell`, which the mark reached.
    pub(crate) fn visit_cell(&mut self, space: &Space, cell: NonNull<u8>) {
        let WeakCell { key, value, .. } = read(cell);
        let Some(key) = NonNull::new(key) else { return };
        // SAFETY: a key is not freed before its cells are emptied.
        let key_header = unsafe { header(key) };
        if key_header.region() != Region::Heap || self.is_live(key_header) {
            self.mark_slot(space, Slot::Precise(value));
        } else if self.weak.is_ending {
            self.weak.waiting.entry(key).or_default().push(cell);
        } else {
            self.weak.unsettled.push(cell);
        }
    }

    /// At the end of a mark: reads again the cells whose key it had not reached. From now on, reading an object marks the
    /// values of the cells that have it as their key.
    pub(crate) fn settle_cells(&mut self, space: &Space) {
        self.weak.is_ending = true;
        for cell in std::mem::take(&mut self.weak.unsettled) {
            self.visit_cell(space, cell);
        }
    }

    /// Marks the values of the cells that wait for `object`, a key that the mark reached.
    pub(crate) fn settle_key(&mut self, space: &Space, object: NonNull<u8>) {
        if self.weak.waiting.is_empty() {
            return;
        }
        for cell in self.weak.waiting.remove(&object).into_iter().flatten() {
            self.mark_slot(space, Slot::Precise(read(cell).value));
        }
    }

    /// Empties the cells whose key the mark did not reach, and adds their notices to `roots`.
    pub(crate) fn empty_cells(&mut self, roots: &mut WeakRoots) {
        for cell in std::mem::take(&mut self.weak.waiting).into_values().flatten() {
            roots.notices.extend(NonNull::new(read(cell).notice));
            let cell = cell.cast::<WeakCell>().as_ptr();
            // SAFETY: a live cell of the heap. The fields are written by address, without a reference to the whole.
            unsafe {
                (&raw mut (*cell).key).write(std::ptr::null_mut());
                (&raw mut (*cell).value).write(std::ptr::null_mut());
                (&raw mut (*cell).notice).write(std::ptr::null_mut());
            }
        }
    }

    /// Ends the part of a mark that settles cells.
    pub(crate) fn end_cells(&mut self) {
        debug_assert!(self.weak.unsettled.is_empty() && self.weak.waiting.is_empty());
        self.weak.is_ending = false;
    }
}

impl Heap {
    /// A weak cell with the key `key`, the value `value` and the notice `notice`, the last two null for none. It may
    /// collect; the three stay alive meanwhile. Another value is stored in the cell as in any other object, with the
    /// write barrier, while the key is alive.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core's limit leaves no room.
    ///
    /// # Panics
    ///
    /// When the key is in an arena, which may end before the cell does.
    ///
    /// # Safety
    ///
    /// `key` is a live object, and the others are live objects or null; none of them is in an arena.
    pub unsafe fn weak_cell(key: NonNull<u8>, value: *mut u8, notice: *mut u8) -> Result<NonNull<u8>, OutOfMemory> {
        // SAFETY: the caller gives a live object.
        let region = unsafe { header(key) }.region();
        assert!(matches!(region, Region::Heap | Region::ReadOnly), "a weak cell has a key that is not of the heap");
        let _key = Self::root(key);
        let _others = [value, notice].map(|other| NonNull::new(other).map(Self::root));
        let cell = Self::try_alloc(kind::WEAK_CELL, size_of::<WeakCell>())?;
        let fields = cell.cast::<WeakCell>().as_ptr();
        // SAFETY: a new object of that size: its first stores need no barrier.
        unsafe {
            (&raw mut (*fields).key).write(key.as_ptr());
            (&raw mut (*fields).value).write(value);
            (&raw mut (*fields).notice).write(notice);
        }
        Ok(cell)
    }

    /// Keeps `object` alive until [`Heap::end_job`]: ECMAScript asks that what a job read through a `WeakRef` stays until
    /// the job ends. An object that is not of the heap needs nothing.
    pub fn keep_for_job(object: NonNull<u8>) {
        with_cell(|cell| {
            let collector = &mut *cell.collector.borrow_mut();
            if collector.space.holds(object) {
                collector.weak.kept.insert(object);
            }
        });
    }

    /// Forgets the objects of [`Heap::keep_for_job`]. The runtime calls it when a task and its microtasks end.
    pub fn end_job() {
        with_cell(|cell| cell.collector.borrow_mut().weak.kept.clear());
    }

    /// The notices of the cells that the collections emptied since the last call, each one once.
    #[must_use]
    pub fn take_notices() -> Vec<RootHandle> {
        let notices = with_cell(|cell| std::mem::take(&mut cell.collector.borrow_mut().weak.notices));
        notices.into_iter().map(Self::root).collect()
    }
}
