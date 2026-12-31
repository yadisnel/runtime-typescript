//! The memory of a heap: segments of 1 MiB cut into pages of 16 KiB, runs of pages with the cells of one size class
//! (`run.rs`), and the runs of large objects (`large.rs`).

use std::alloc::Layout;
use std::ptr::NonNull;
use std::time::Instant;

use crate::cells::Cells;
use crate::chunk_map::ChunkMap;
use crate::header::Flags;
use crate::memory::Memory;
use crate::params::CHUNK_SIZE;
use crate::run::{CollectKind, Pages, Place, Run};
use crate::secret::wipe;
use crate::size_class::{COUNT, class_size};

/// A page of a segment.
pub(crate) const PAGE: usize = 16 << 10;
/// The pages of a segment.
pub(crate) const PAGES: usize = CHUNK_SIZE / PAGE;
/// Classes of larger cells use runs of 4 pages, so that the tail a run cannot use stays under an eighth.
const ONE_PAGE_MAX: usize = 2 << 10;
/// Empty segments kept for the next allocation.
const SPARE_SEGMENTS: usize = 1;
/// The runs that an allocation sweeps at most while it looks for one with room: a heap of a few gigabytes has many
/// thousands of them full.
const SWEEPS: usize = 32;

/// Memory from the core's allocator: 1 MiB, or more for one object.
#[derive(Debug)]
struct Segment {
    base: NonNull<u8>,
    layout: Layout,
    /// One bit per page, 1 when free. A segment of one object has none.
    free: u64,
    /// The run of each page in use.
    runs: [u32; PAGES],
}

/// The runs of a size class.
#[derive(Debug, Default)]
struct Class {
    current: Option<u32>,
    available: Vec<u32>,
    unswept: Vec<u32>,
}

/// The memory of a heap.
#[derive(Debug)]
pub(crate) struct Space {
    segments: Vec<Option<Segment>>,
    chunks: ChunkMap,
    runs: Vec<Option<Run>>,
    /// Numbers of `runs` to use again.
    spare_runs: Vec<u32>,
    classes: Vec<Class>,
    unswept_large: Vec<u32>,
    /// The runs allocated in since the last collection.
    young: Vec<u32>,
    /// The bytes of the cells in use, the dead ones not swept yet included.
    pub(crate) bytes: usize,
    empty_segments: usize,
    /// Whether an object was marked as a secret.
    pub(crate) has_secrets: bool,
}

impl Space {
    pub(crate) fn new() -> Self {
        Self {
            segments: Vec::new(),
            chunks: ChunkMap::default(),
            runs: Vec::new(),
            spare_runs: Vec::new(),
            classes: (0..COUNT).map(|_| Class::default()).collect(),
            unswept_large: Vec::new(),
            young: Vec::new(),
            bytes: 0,
            empty_segments: 0,
            has_secrets: false,
        }
    }

    pub(crate) fn run(&self, id: u32) -> &Run {
        self.runs[id as usize].as_ref().expect("the number of a run in use")
    }

    fn run_mut(&mut self, id: u32) -> &mut Run {
        self.runs[id as usize].as_mut().expect("the number of a run in use")
    }

    /// Every run in use.
    pub(crate) fn runs(&self) -> impl Iterator<Item = &Run> {
        self.runs.iter().flatten()
    }

    /// Gives `cells` more free cells of `class` and takes one, not cleared. `None` without memory.
    pub(crate) fn refill(&mut self, class: usize, cells: &Cells, memory: &Memory) -> Option<NonNull<u8>> {
        self.settle_class(class, cells);
        let id = match self.classes[class].current {
            Some(id) if self.run(id).has_room() => id,
            full => {
                if let Some(full) = full {
                    self.run_mut(full).place = Place::Full;
                }
                let next = self.next_run(class, memory);
                self.classes[class].current = next;
                next?
            }
        };
        let run = self.run_mut(id);
        run.place = Place::Current;
        let was_young = std::mem::replace(&mut run.young, true);
        cells.give(class, run.hand_over());
        if !was_young {
            self.young.push(id);
        }
        cells.take(class)
    }

    /// Gives the current run of `class` the cells that are left in `cells`, and counts those that were taken.
    fn settle_class(&mut self, class: usize, cells: &Cells) {
        let (left, taken) = cells.end(class);
        if let Some(id) = self.classes[class].current {
            self.run_mut(id).take_back(left, taken);
            self.bytes += taken * class_size(class);
        }
    }

    /// Leaves `cells` empty, before the current runs change.
    pub(crate) fn settle(&mut self, cells: &Cells) {
        for class in 0..COUNT {
            self.settle_class(class, cells);
        }
    }

    /// A run of `class` with free cells: one swept now, one swept before, or a new one.
    fn next_run(&mut self, class: usize, memory: &Memory) -> Option<u32> {
        for _ in 0..SWEEPS {
            let Some(id) = self.classes[class].unswept.pop() else { break };
            if self.sweep(id, memory) && self.run(id).has_room() {
                // Sweeping put it with the available ones, last.
                self.classes[class].available.pop();
                return Some(id);
            }
        }
        if let Some(id) = self.classes[class].available.pop() {
            return Some(id);
        }
        let cell = class_size(class);
        let pages = if cell <= ONE_PAGE_MAX { 1 } else { 4 };
        self.new_run(cell, pages * PAGE / cell, pages, class, memory)
    }

    /// A run of `count` cells in `pages` pages of a segment.
    pub(crate) fn new_run(
        &mut self,
        cell: usize,
        count: usize,
        pages: usize,
        class: usize,
        memory: &Memory,
    ) -> Option<u32> {
        let pages = self.find_pages(pages, memory)?;
        let id = self.spare_runs.pop().unwrap_or_else(|| {
            self.runs.push(None);
            index(self.runs.len() - 1)
        });
        let owner = self.segments[pages.segment as usize].as_mut()?;
        owner.free &= !page_mask(pages.first, pages.count);
        owner.runs[pages.first..(pages.first + pages.count).min(PAGES)].fill(id);
        // SAFETY: the pages are inside the segment.
        let base = unsafe { owner.base.add(pages.first * PAGE) };
        self.runs[id as usize] = Some(Run::new(base, cell, count, class, pages));
        Some(id)
    }

    /// `count` free pages in a row; those of a new segment when none has them.
    fn find_pages(&mut self, count: usize, memory: &Memory) -> Option<Pages> {
        for (id, segment) in self.segments.iter().enumerate() {
            let Some(segment) = segment else { continue };
            if let Some(first) = first_free(segment.free, count) {
                if segment.free == u64::MAX {
                    self.empty_segments -= 1;
                }
                return Some(Pages { segment: index(id), first, count });
            }
        }
        self.new_segment(count, memory).map(|segment| Pages { segment, first: 0, count })
    }

    /// A segment for a run of `pages`: 1 MiB, or as many pages as a larger object takes.
    fn new_segment(&mut self, pages: usize, memory: &Memory) -> Option<u32> {
        let size = (pages * PAGE).max(CHUNK_SIZE);
        let layout = Layout::from_size_align(size, CHUNK_SIZE).ok()?;
        let base = memory.take(layout)?;
        let free = if pages > PAGES { 0 } else { u64::MAX };
        let id = self.segments.iter().position(Option::is_none).unwrap_or_else(|| {
            self.segments.push(None);
            self.segments.len() - 1
        });
        self.segments[id] = Some(Segment { base, layout, free, runs: [0; PAGES] });
        for chunk in 0..size.div_ceil(CHUNK_SIZE) {
            self.chunks.insert(base.addr().get() + chunk * CHUNK_SIZE, index(id));
        }
        Some(index(id))
    }

    /// The run whose pages hold `address`.
    pub(crate) fn run_at(&self, address: usize) -> Option<u32> {
        let segment = self.segments[self.chunks.get(address)? as usize].as_ref()?;
        let offset = address - segment.base.addr().get();
        if segment.layout.size() > CHUNK_SIZE {
            return (offset < segment.layout.size()).then_some(segment.runs[0]);
        }
        let page = offset / PAGE;
        (segment.free & page_mask(page, 1) == 0).then_some(segment.runs[page])
    }

    /// The object that holds `address`, whatever part of it.
    pub(crate) fn find(&self, address: usize) -> Option<NonNull<u8>> {
        self.run(self.run_at(address)?).find(address)
    }

    /// Whether `object` is an object of the heap; `false` for memory of something else.
    ///
    /// # Panics
    ///
    /// When it points into the heap but not to the start of an object.
    pub(crate) fn holds(&self, object: NonNull<u8>) -> bool {
        let address = object.addr().get();
        let inside = self.run_at(address).is_some();
        assert!(!inside || self.find(address) == Some(object), "{object:p} points into the heap, not to an object");
        inside
    }

    /// Sweeps a run out of the lists and puts it back where it belongs; `false` when it was empty and is gone.
    fn sweep(&mut self, id: u32, memory: &Memory) -> bool {
        let run = self.run_mut(id);
        let Place::Unswept(kind) = run.place else { return true };
        let (freed, cell, class) = (run.sweep(kind), run.cell, run.class);
        run.place = if run.has_room() { Place::Available } else { Place::Full };
        let (place, empty) = (run.place, run.used == 0);
        self.bytes -= freed * cell;
        if empty {
            self.release(id, memory);
            return false;
        }
        if place == Place::Available {
            self.classes[class].available.push(id);
        }
        true
    }

    /// Gives the pages of an empty run back to its segment, and the segment back to the core when it is empty too.
    fn release(&mut self, id: u32, memory: &Memory) {
        let Some(run) = self.runs[id as usize].take() else { return };
        self.spare_runs.push(id);
        let at = run.pages.segment as usize;
        let Some(segment) = self.segments[at].as_mut() else { return };
        if run.pages.count <= PAGES {
            segment.free |= page_mask(run.pages.first, run.pages.count);
            if segment.free != u64::MAX {
                return;
            }
            self.empty_segments += 1;
            if self.empty_segments <= SPARE_SEGMENTS {
                return;
            }
            self.empty_segments -= 1;
        }
        self.drop_segment(at, memory);
    }

    fn drop_segment(&mut self, at: usize, memory: &Memory) {
        if let Some(segment) = self.segments[at].take() {
            self.chunks.remove(segment.base.addr().get(), segment.layout.size());
            // SAFETY: the segment's memory, taken with this layout; it has no run any more.
            unsafe { memory.give(segment.base, segment.layout) };
        }
    }

    /// Sweeps one run; `false` when none is waiting.
    pub(crate) fn sweep_one(&mut self, memory: &Memory) -> bool {
        let waiting = self.unswept_large.pop().or_else(|| self.classes.iter_mut().find_map(|c| c.unswept.pop()));
        if let Some(id) = waiting {
            self.sweep(id, memory);
        }
        waiting.is_some()
    }

    /// Sweeps until the time is over; `true` when nothing waits.
    pub(crate) fn sweep_until(&mut self, memory: &Memory, until: Instant) -> bool {
        while self.sweep_one(memory) {
            if Instant::now() >= until {
                return false;
            }
        }
        true
    }

    /// Sweeps every run that is waiting.
    pub(crate) fn sweep_all(&mut self, memory: &Memory) {
        while self.sweep_one(memory) {}
    }

    /// Sweeps the large objects that are waiting, whose memory is worth more than the time it takes.
    pub(crate) fn sweep_large(&mut self, memory: &Memory) {
        while let Some(id) = self.unswept_large.pop() {
            self.sweep(id, memory);
        }
    }

    /// After a collection of `kind` marked the live objects: every run it can free from waits to be swept. After a
    /// minor collection those are the runs with young objects.
    pub(crate) fn begin_sweep(&mut self, kind: CollectKind) {
        let young = std::mem::take(&mut self.young);
        let waiting: Vec<u32> = match kind {
            CollectKind::Minor => young,
            CollectKind::Major => (0..index(self.runs.len())).filter(|&id| self.runs[id as usize].is_some()).collect(),
        };
        for class in 0..self.classes.len() {
            // A current run without young objects has not been allocated in; it keeps its free cells.
            if let Some(id) = self.classes[class].current.take() {
                let run = self.run_mut(id);
                run.place = if run.has_room() { Place::Available } else { Place::Full };
                if run.place == Place::Available {
                    self.classes[class].available.push(id);
                }
            }
        }
        for id in waiting {
            let run = self.run_mut(id);
            (run.place, run.young) = (Place::Unswept(kind), false);
            let class = run.class;
            self.classes.get_mut(class).map_or(&mut self.unswept_large, |class| &mut class.unswept).push(id);
        }
        for class in &mut self.classes {
            let runs = &self.runs;
            class.available.retain(|&id| runs[id as usize].as_ref().is_some_and(|run| run.place == Place::Available));
        }
    }

    /// The run of `address`, when it is of this heap, to work on its cards.
    pub(crate) fn run_at_mut(&mut self, address: usize) -> Option<&mut Run> {
        let id = self.run_at(address)?;
        self.runs[id as usize].as_mut()
    }

    /// Notes that a large object was allocated in run `id`.
    pub(crate) fn note_large(&mut self, id: u32) {
        let run = self.run_mut(id);
        run.place = Place::Full;
        let cell = run.cell;
        self.young.push(id);
        self.bytes += cell;
    }

    /// Takes the cell of the new run `id`.
    pub(crate) fn take_from(&mut self, id: u32) -> Option<NonNull<u8>> {
        self.run_mut(id).take_new()
    }

    /// Gives every segment back, when the core stops.
    pub(crate) fn clear(&mut self, memory: &Memory) {
        if self.has_secrets {
            self.wipe_secrets();
        }
        for at in 0..self.segments.len() {
            self.drop_segment(at, memory);
        }
        *self = Self::new();
    }

    /// Overwrites the objects marked as secrets, the dead ones not swept yet included.
    pub(crate) fn wipe_secrets(&self) {
        for run in self.runs() {
            run.each_used_cell(|object, header| {
                if header.has(Flags::SECRET) {
                    // SAFETY: the cell of an object that no code will use.
                    unsafe { wipe(object, run.cell) };
                }
            });
        }
    }
}

/// A position as the 32-bit number the tables store; a core has far fewer runs than 2^32.
fn index(at: usize) -> u32 {
    u32::try_from(at).expect("under 2^32 runs and segments")
}

/// The bits of `pages` pages from `first`; every bit when there are more than a segment has.
fn page_mask(first: usize, pages: usize) -> u64 {
    if pages >= PAGES { u64::MAX } else { ((1 << pages) - 1) << first }
}

/// The first of `pages` one bits in a row.
fn first_free(free: u64, pages: usize) -> Option<usize> {
    if pages > PAGES {
        return None;
    }
    // Each step keeps the bits that also have their neighbour, so what is left starts `pages` ones in a row.
    let starts = (1..pages).fold(free, |starts, step| starts & (free >> step));
    (starts != 0).then(|| starts.trailing_zeros() as usize)
}
