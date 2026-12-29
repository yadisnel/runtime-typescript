//! A run of pages with cells of one size (FR-003): the cells of a size class, or the one cell of a large object. A cell
//! is free when its header has the type id 0; the cells past the bump index were never used and are not initialized.

use std::ptr::NonNull;

use crate::header::{Flags, Header, Region};
use crate::object::{header, kind, set_header};
use crate::params::CARD_SIZE;
use crate::secret::wipe;

/// Which objects a collection frees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectKind {
    /// The young ones it did not reach.
    Minor,
    /// All it did not reach.
    Major,
}

/// The run of a large object has this class.
pub(crate) const LARGE: usize = usize::MAX;

/// Where a run is in the lists of its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// The run its class allocates from.
    Current,
    /// Swept, with free cells.
    Available,
    /// Swept, without free cells.
    Full,
    /// Waiting to be swept after a collection of this kind.
    Unswept(CollectKind),
}

/// Pages of a segment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pages {
    pub(crate) segment: u32,
    pub(crate) first: usize,
    pub(crate) count: usize,
}

/// A run.
#[derive(Debug)]
pub(crate) struct Run {
    base: NonNull<u8>,
    /// The bytes of a cell.
    pub(crate) cell: usize,
    /// How many cells there are.
    count: usize,
    /// The first cell never used.
    bump: usize,
    /// The last freed cell; its second word links to the next one.
    free: Option<NonNull<u8>>,
    /// The cells in use, the dead ones not swept yet included.
    pub(crate) used: usize,
    /// The size class, or [`LARGE`].
    pub(crate) class: usize,
    /// The segment it is cut from, its first page there and how many it has.
    pub(crate) pages: Pages,
    pub(crate) place: Place,
    /// Whether it holds an object allocated since the last collection.
    pub(crate) young: bool,
    /// One byte per card, 1 when dirty; empty until the first dirty one.
    cards: Vec<u8>,
}

impl Run {
    /// A run of `count` cells of `cell` bytes at `base`, in `pages`.
    pub(crate) fn new(base: NonNull<u8>, cell: usize, count: usize, class: usize, pages: Pages) -> Self {
        Self {
            base,
            cell,
            count,
            bump: 0,
            free: None,
            used: 0,
            class,
            pages,
            place: Place::Current,
            young: false,
            cards: Vec::new(),
        }
    }

    /// The start of cell `index`.
    fn cell_at(&self, index: usize) -> NonNull<u8> {
        debug_assert!(index < self.count);
        // SAFETY: the run's memory holds `count` cells from `base`.
        unsafe { self.base.add(index * self.cell) }
    }

    /// The header of the used or free cell at `index`, under the bump index.
    fn header_at(&self, index: usize) -> Header {
        debug_assert!(index < self.bump);
        // SAFETY: the cells under the bump index are initialized and start with a header.
        unsafe { header(self.cell_at(index)) }
    }

    /// Takes a free cell; its bytes are not cleared.
    pub(crate) fn take(&mut self) -> Option<NonNull<u8>> {
        let cell = if let Some(cell) = self.free {
            // SAFETY: a free cell has at least 16 bytes, and `release` wrote the link in the second word.
            self.free = unsafe { cell.cast::<Option<NonNull<u8>>>().add(1).read() };
            cell
        } else if self.bump < self.count {
            self.bump += 1;
            self.cell_at(self.bump - 1)
        } else {
            return None;
        };
        self.used += 1;
        self.young = true;
        Some(cell)
    }

    /// Whether [`take`](Self::take) would give a cell.
    pub(crate) fn has_room(&self) -> bool {
        self.free.is_some() || self.bump < self.count
    }

    /// The object that holds `address`, an address of the run's pages.
    pub(crate) fn find(&self, address: usize) -> Option<NonNull<u8>> {
        let index = (address - self.base.addr().get()) / self.cell;
        (index < self.bump && self.header_at(index).type_id() != kind::FREE).then(|| self.cell_at(index))
    }

    /// Calls `f` with every object and its header.
    pub(crate) fn each_object(&self, mut f: impl FnMut(NonNull<u8>, Header)) {
        for index in 0..self.bump {
            let header = self.header_at(index);
            if header.type_id() != kind::FREE {
                f(self.cell_at(index), header);
            }
        }
    }

    /// Frees the objects a collection of `kind` left unmarked, and makes the others old. The free list is built anew,
    /// lowest address first. Gives how many it freed.
    pub(crate) fn sweep(&mut self, kind: CollectKind) -> usize {
        let before = self.used;
        (self.free, self.used) = (None, 0);
        for index in (0..self.bump).rev() {
            let (cell, header) = (self.cell_at(index), self.header_at(index));
            let old = kind == CollectKind::Minor && header.has(Flags::OLD);
            let live = header.has(Flags::MARK) || old;
            if header.type_id() == kind::FREE || !live {
                if header.has(Flags::SECRET) {
                    // SAFETY: a dead object, whose cell nothing uses.
                    unsafe { wipe(cell, self.cell) };
                }
                // SAFETY: nothing uses the cell: it was free, or the collection found no way to it. It has at least 16
                // bytes.
                unsafe {
                    set_header(cell, Header::new(kind::FREE, Region::Heap));
                    cell.cast::<Option<NonNull<u8>>>().add(1).write(self.free);
                }
                self.free = Some(cell);
            } else {
                // SAFETY: a live object of the heap.
                unsafe { set_header(cell, header.without(Flags::MARK).with(Flags::OLD)) };
                self.used += 1;
            }
        }
        before - self.used
    }

    /// Makes the card of `address` dirty; `true` when it was clean.
    pub(crate) fn dirty_card(&mut self, address: usize) -> bool {
        if self.cards.is_empty() {
            self.cards = vec![0; (self.count * self.cell).div_ceil(CARD_SIZE)];
        }
        let card = &mut self.cards[(address - self.base.addr().get()) / CARD_SIZE];
        std::mem::replace(card, 1) == 0
    }

    /// Makes the card of `address` clean.
    pub(crate) fn clean_card(&mut self, address: usize) {
        self.cards[(address - self.base.addr().get()) / CARD_SIZE] = 0;
    }

    /// Calls `f` with every old object that the card of `address` touches and the bytes of it that are in the card.
    pub(crate) fn card_objects(&self, address: usize, mut f: impl FnMut(NonNull<u8>, Header, usize, usize)) {
        let offset = address - self.base.addr().get();
        let start = offset - offset % CARD_SIZE;
        let end = start + CARD_SIZE;
        for index in start / self.cell..end.div_ceil(self.cell).min(self.bump) {
            let (header, at) = (self.header_at(index), index * self.cell);
            if header.type_id() != kind::FREE && header.has(Flags::OLD | Flags::MARK) {
                f(self.cell_at(index), header, start.saturating_sub(at), (end - at).min(self.cell));
            }
        }
    }
}
