//! Marking (FR-004, FR-005): a stack of objects whose pointers are still to be read. A mark can stop between two of
//! them and go on later; the write barrier marks what the program stores in the meantime, and the roots are read again
//! at the end.

use std::ptr::NonNull;
use std::time::Instant;

use crate::header::{Flags, Header, Region};
use crate::object::{Elements, header, is_object, kind, set_header};
use crate::params::CARD_SIZE;
use crate::run::CollectKind;
use crate::size_class::class_size;
use crate::space::Space;
use crate::type_info::{AMBIGUOUS, Types};
use crate::weak::WeakMark;

/// The bytes of an object read at once; a larger one is read in parts, so that one array does not fill a slice.
const PART: usize = 32 << 10;
/// Objects read between two looks at the clock.
const OBJECTS_PER_LOOK: usize = 32;

/// A pointer field found in an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    /// `null`, `undefined`, an inline `bigint` or the start of an object.
    Precise(*mut u8),
    /// Any value: it counts only when it points into an object of the heap.
    Ambiguous(*mut u8),
}

/// The bytes of the cell of a heap object.
pub(crate) fn cell_size(space: &Space, object: NonNull<u8>, header: Header) -> usize {
    match header.collector_bits() {
        // A large object: its run knows.
        0 => space.run_at(object.addr().get()).map_or(0, |id| space.run(id).cell),
        class => class_size(usize::from(class) - 1),
    }
}

/// Calls `f` with the offset and the value of every pointer field of `object` in its bytes `from..to`.
///
/// # Safety
///
/// `object` is a live heap object with this header, initialized up to `to`.
pub(crate) unsafe fn each_slot(
    types: &Types,
    object: NonNull<u8>,
    header: Header,
    (from, to): (usize, usize),
    f: &mut dyn FnMut(usize, Slot),
) {
    // The fields that start in the range, of the entries of a type repeated from `first`.
    let mut visit = |type_id: u32, first: usize| {
        for offset in types.get(type_id).pointer_offsets {
            let at = first + (offset & !AMBIGUOUS) as usize;
            if (from..to).contains(&at) {
                // SAFETY: the type says a pointer-sized field is there; the object is live and initialized.
                let value = unsafe { object.cast::<*mut u8>().byte_add(at).read() };
                f(at, if offset & AMBIGUOUS == 0 { Slot::Precise(value) } else { Slot::Ambiguous(value) });
            }
        }
    };
    if header.type_id() != kind::ELEMENTS {
        return visit(header.type_id(), 0);
    }
    // SAFETY: an element buffer starts with its preamble.
    let Elements { elem_type, elem_size, .. } = unsafe { object.cast::<Elements>().read() };
    if elem_size == 0 || elem_type == kind::RAW {
        return;
    }
    let (start, size) = (size_of::<Elements>(), elem_size as usize);
    let mut element = start + from.saturating_sub(start) / size * size;
    // The room after the last whole element of the cell is not an element.
    while element < to {
        visit(elem_type, element);
        element += size;
    }
}

/// An object to read, from an offset on.
type Work = (NonNull<u8>, usize);

/// The state of a mark.
#[derive(Debug)]
pub(crate) struct Marker {
    kind: CollectKind,
    /// Whether the heap is checked at the end: a field that holds no object is left for the check to report.
    verify: bool,
    stack: Vec<Work>,
    /// The bytes of the objects this mark reached.
    pub(crate) bytes: usize,
    /// The objects reached first by a word of a stack or by another ambiguous value.
    pub(crate) conservative: u64,
    pub(crate) weak: WeakMark,
}

impl Marker {
    pub(crate) fn new(verify: bool) -> Self {
        Self {
            kind: CollectKind::Major,
            verify,
            stack: Vec::new(),
            bytes: 0,
            conservative: 0,
            weak: WeakMark::default(),
        }
    }

    /// Starts a mark.
    pub(crate) fn start(&mut self, kind: CollectKind) {
        debug_assert!(self.stack.is_empty());
        (self.kind, self.bytes, self.conservative) = (kind, 0, 0);
    }

    /// The objects that are still to be read: right after the roots, those that they hold.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = NonNull<u8>> {
        self.stack.iter().map(|work| work.0)
    }

    pub(crate) fn kind(&self) -> CollectKind {
        self.kind
    }

    /// Whether the mark reached an object, or takes it as alive because it is old.
    pub(crate) fn is_live(&self, header: Header) -> bool {
        header.has(Flags::MARK) || (self.kind == CollectKind::Minor && header.has(Flags::OLD))
    }

    /// Marks `object`, the start of a live object of any region; `true` when it was not reached before.
    pub(crate) fn mark(&mut self, space: &Space, object: NonNull<u8>) -> bool {
        // SAFETY: the caller gives a live object.
        let header = unsafe { header(object) };
        if header.region() != Region::Heap || self.is_live(header) {
            return false;
        }
        // SAFETY: a live object of the heap, which is writable.
        unsafe { set_header(object, header.with(Flags::MARK)) };
        self.bytes += cell_size(space, object, header);
        self.stack.push((object, 0));
        true
    }

    /// Marks the object that `address` points into, when it is of the heap.
    pub(crate) fn mark_ambiguous(&mut self, space: &Space, address: usize) {
        if space.find(address).is_some_and(|object| self.mark(space, object)) {
            self.conservative += 1;
        }
    }

    /// Marks what a field points to.
    pub(crate) fn mark_slot(&mut self, space: &Space, slot: Slot) {
        match slot {
            Slot::Precise(value) if is_object(value.addr()) => {
                let address = value.addr();
                let wrong = self.verify
                    && space.run_at(address).is_some()
                    && space.find(address).map(NonNull::as_ptr) != Some(value);
                if let Some(object) = NonNull::new(value).filter(|_| !wrong) {
                    self.mark(space, object);
                }
            }
            Slot::Precise(_) => {}
            Slot::Ambiguous(value) => self.mark_ambiguous(space, value.addr()),
        }
    }

    /// Reads the objects of the stack until it is empty or the time is over; `true` when it is empty.
    pub(crate) fn drain(&mut self, space: &Space, types: &Types, until: Option<Instant>) -> bool {
        let mut left = OBJECTS_PER_LOOK;
        while let Some((object, from)) = self.stack.pop() {
            // SAFETY: a live object of the heap: it was marked.
            let header = unsafe { header(object) };
            if from == 0 {
                self.settle_key(space, object);
                if header.type_id() == kind::WEAK_CELL {
                    self.visit_cell(space, object);
                }
            }
            let size = cell_size(space, object, header);
            let to = size.min(from + PART);
            if to < size {
                self.stack.push((object, to));
            }
            // SAFETY: as above; a cell is initialized whole when it is allocated.
            unsafe { each_slot(types, object, header, (from, to), &mut |_, slot| self.mark_slot(space, slot)) };
            left -= 1;
            if left == 0 {
                left = OBJECTS_PER_LOOK;
                if until.is_some_and(|until| Instant::now() >= until) {
                    return self.stack.is_empty();
                }
            }
        }
        true
    }

    /// Marks the young objects that the old objects of a dirty card point to.
    pub(crate) fn mark_card(&mut self, space: &Space, types: &Types, card: usize) {
        debug_assert!(card.is_multiple_of(CARD_SIZE));
        let Some(id) = space.run_at(card) else { return };
        space.run(id).card_objects(card, |object, header, from, to| {
            if header.type_id() == kind::WEAK_CELL {
                self.visit_cell(space, object);
            }
            // SAFETY: a live object of the heap, initialized whole.
            unsafe { each_slot(types, object, header, (from, to), &mut |_, slot| self.mark_slot(space, slot)) };
        });
    }
}
