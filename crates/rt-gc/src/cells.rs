//! The free cells that the allocation of small objects takes without the collector: for each size class, a list of cells of
//! its current run. The run gets back what is left, and how many were taken, when another list comes or when a collection
//! ends its mark.

use std::cell::Cell;
use std::ptr::NonNull;

use crate::size_class::{COUNT, class_size};

/// The list of a size class. The second word of a free cell links to the next one.
#[derive(Debug, Default)]
struct List {
    first: Cell<Option<NonNull<u8>>>,
    taken: Cell<usize>,
}

/// The lists of a heap, by size class.
#[derive(Debug)]
pub(crate) struct Cells {
    lists: [List; COUNT],
}

impl Cells {
    pub(crate) fn new() -> Self {
        Self { lists: std::array::from_fn(|_| List::default()) }
    }

    /// Takes a cell of `class`; its bytes are not cleared. `None` when the list has no more.
    #[inline]
    pub(crate) fn take(&self, class: usize) -> Option<NonNull<u8>> {
        let list = &self.lists[class];
        let cell = list.first.get()?;
        // SAFETY: a free cell has at least 16 bytes, and the run wrote the link in the second word.
        list.first.set(unsafe { cell.cast::<Option<NonNull<u8>>>().add(1).read() });
        list.taken.set(list.taken.get() + 1);
        Some(cell)
    }

    /// Gives `class` the free cells that start at `first`.
    pub(crate) fn give(&self, class: usize, first: Option<NonNull<u8>>) {
        self.lists[class].first.set(first);
    }

    /// Leaves `class` without cells: gives the first of those left and how many were taken.
    pub(crate) fn end(&self, class: usize) -> (Option<NonNull<u8>>, usize) {
        let list = &self.lists[class];
        (list.first.take(), list.taken.take())
    }

    /// The bytes of the cells taken that no run has counted yet.
    pub(crate) fn taken_bytes(&self) -> usize {
        self.lists.iter().enumerate().map(|(class, list)| list.taken.get() * class_size(class)).sum()
    }
}
