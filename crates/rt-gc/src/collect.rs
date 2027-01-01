//! A collection: the mark, whole or in slices while the core is idle, and what follows it: the
//! finalizers, the check of the heap and the runs that wait to be swept.

use std::time::{Duration, Instant};

use crate::census::{self, Census};
use crate::core_ctx;
use crate::finalize::Finalizers;
use crate::generations::DirtyCards;
use crate::heap::HeapCell;
use crate::mark::Marker;
use crate::roots::{Handles, RootSource, Roots};
use crate::run::CollectKind;
use crate::space::Space;
use crate::stats::HeapStats;
use crate::type_info::Types;
use crate::weak::WeakRoots;
use crate::{conservative, verify};

/// The bytes that the program allocates between two slices of a collection that it does not leave to an idle core.
const STEP: usize = 1 << 20;
/// How many times the slice of an idle core such a slice takes: with the bytes of [`STEP`], a mark of a gigabyte ends
/// after a few hundred of them.
const SLICES: u32 = 2;

/// The collector of a heap.
#[derive(Debug)]
pub(crate) struct Collector {
    pub(crate) space: Space,
    pub(crate) types: Types,
    pub(crate) marker: Marker,
    pub(crate) handles: Handles,
    pub(crate) sources: Vec<RootSource>,
    pub(crate) finalizers: Finalizers,
    pub(crate) cards: DirtyCards,
    pub(crate) weak: WeakRoots,
    pub(crate) stats: HeapStats,
    /// Whether a mark is under way.
    marking: bool,
    /// The live bytes that the last major collection left.
    major_live: usize,
    /// The live bytes that make the next collection a major one.
    major_at: usize,
    /// The bytes allocated since the last collection that end the mark under way without more slices.
    mark_by: usize,
}

impl Collector {
    pub(crate) fn new(verify: bool) -> Self {
        Self {
            space: Space::new(),
            types: Types::default(),
            marker: Marker::new(verify),
            handles: Handles::default(),
            sources: Vec::new(),
            finalizers: Finalizers::default(),
            cards: DirtyCards::default(),
            weak: WeakRoots::default(),
            stats: HeapStats::default(),
            marking: false,
            major_live: 0,
            major_at: 0,
            mark_by: 0,
        }
    }

    /// The collection the heap needs next: with generations, a minor one until the live bytes reach what the last
    /// major one allowed.
    pub(crate) fn next_kind(&self, cell: &HeapCell) -> CollectKind {
        let grown = self.stats.live_bytes >= self.major_at.max(cell.params.old_growth(0));
        if cell.params.generational && !grown { CollectKind::Minor } else { CollectKind::Major }
    }

    /// Counts a pause of the mark under way, or of the one that has just ended.
    fn paused(&mut self, start: Instant) {
        let pauses = match self.marker.kind() {
            CollectKind::Minor => &mut self.stats.minor_pauses,
            CollectKind::Major => &mut self.stats.major_pauses,
        };
        pauses.add_time(start.elapsed());
    }

    /// Runs a collection to its end. A mark under way ends as the major one it is.
    pub(crate) fn collect(&mut self, cell: &HeapCell, kind: CollectKind) {
        let start = Instant::now();
        if self.marking {
            self.finish_slices(cell);
        } else {
            self.begin(cell, kind);
            self.finish(cell);
        }
        self.paused(start);
    }

    /// What an allocation does when as many bytes were allocated as the heap allows. A major collection of a large heap
    /// goes in slices, one for each [`STEP`] that the program allocates, so that no allocation waits for all of it.
    pub(crate) fn on_threshold(&mut self, cell: &HeapCell) {
        let kind = self.next_kind(cell);
        if cell.params.stress || !self.marking && kind == CollectKind::Minor {
            return self.collect(cell, kind);
        }
        let start = Instant::now();
        let until = start + SLICES * cell.params.slice;
        let was_marking = self.marking;
        // A sweep that does not end in time does so whole, before the program has taken much more.
        let sweep_by = 2 * cell.params.min_threshold.max(self.stats.live_bytes / 8);
        let is_late = cell.allocated.get() >= sweep_by;
        if !was_marking && (self.space.sweep_until(&cell.memory, until) || is_late) {
            self.begin(cell, CollectKind::Major);
        }
        let is_over = self.marking
            && (self.marker.drain(&self.space, &self.types, Some(until)) || cell.allocated.get() >= self.mark_by);
        match is_over {
            true if was_marking => self.finish_slices(cell),
            // The program did nothing since the roots were read.
            true => self.finish(cell),
            false => cell.threshold.set(cell.allocated.get() + STEP),
        }
        self.stats.major_pauses.add_time(start.elapsed());
    }

    /// Starts a mark with the roots.
    fn begin(&mut self, cell: &HeapCell, kind: CollectKind) {
        if kind == CollectKind::Major {
            // The marks of the last collection are cleared by its sweep. A minor one adds its own to them.
            self.space.sweep_all(&cell.memory);
        }
        self.mark_by = cell.allocated.get() + (self.stats.live_bytes / 2).max(cell.params.min_threshold);
        self.types.refresh();
        self.marker.start(kind);
        self.mark_roots(cell);
        self.set_marking(true);
    }

    fn set_marking(&mut self, on: bool) {
        self.marking = on;
        core_ctx::with(|core| core.marking.set(usize::from(on)));
    }

    fn mark_roots(&mut self, cell: &HeapCell) {
        let Self { space, marker, handles, sources, finalizers, weak, .. } = self;
        for object in handles.objects().chain(finalizers.ready()).chain(weak.objects()) {
            marker.mark(space, object);
        }
        for source in sources {
            source(&mut Roots { marker, space });
        }
        // An arena object may hold the only pointer to a heap object, so the arenas in use are read like stacks.
        for (start, end) in cell.pool.borrow().arenas().flat_map(crate::arena::Arena::filled) {
            // SAFETY: arena memory with objects, which is initialized when it is allocated.
            unsafe { conservative::mark_words(marker, space, start, end) };
        }
        for (start, end) in cell.stacks.borrow().iter().map(|stack| stack.words()) {
            // SAFETY: a stack that waits, from the stack pointer of its code up.
            unsafe { conservative::mark_words(marker, space, start, end) };
        }
        conservative::mark_stack(marker, space, core_ctx::with(|core| core.stack_base.get()));
    }

    /// Ends a mark that ran in slices: the roots are read again, because the program changed them since.
    fn finish_slices(&mut self, cell: &HeapCell) {
        self.types.refresh();
        self.mark_roots(cell);
        self.finish(cell);
    }

    /// Ends the mark: everything the roots and the dirty cards reach.
    fn finish(&mut self, cell: &HeapCell) {
        for card in self.cards.take(&mut self.space) {
            if self.marker.kind() == CollectKind::Minor {
                self.marker.mark_card(&self.space, &self.types, card);
            }
        }
        self.marker.drain(&self.space, &self.types, None);
        self.marker.settle_cells(&self.space);
        self.marker.drain(&self.space, &self.types, None);
        // Before the finalizers bring their objects back: nothing gets one of them through a cell.
        self.marker.empty_cells(&mut self.weak);
        self.finalizers.find_dead(&mut self.marker, &self.space);
        self.marker.drain(&self.space, &self.types, None);
        // Those that came back with an object of a finalizer.
        self.marker.empty_cells(&mut self.weak);
        self.marker.end_cells();
        self.set_marking(false);
        if cell.params.verify {
            let in_arena = |address| cell.pool.borrow().contains(address);
            if let Err(error) = verify::check(&self.marker, &self.space, &self.types, &in_arena) {
                panic!("{error}");
            }
        }
        self.end_cycle(cell);
    }

    /// The figures of the collection, when the next one starts, and the runs to sweep.
    fn end_cycle(&mut self, cell: &HeapCell) {
        let (kind, params) = (self.marker.kind(), &cell.params);
        self.stats.conservative_objects = self.marker.conservative;
        if kind == CollectKind::Minor {
            self.stats.minor_collections += 1;
            self.stats.live_bytes += self.marker.bytes;
        } else {
            self.stats.major_collections += 1;
            self.stats.live_bytes = self.marker.bytes;
            self.major_live = self.stats.live_bytes;
            self.major_at = self.stats.live_bytes + params.old_growth(self.stats.live_bytes);
        }
        let growth = if params.generational { 0 } else { params.growth_of(self.stats.live_bytes) };
        cell.threshold.set(params.threshold(growth));
        self.stats.allocated_bytes += cell.allocated.replace(0) as u64;
        self.space.settle(&cell.cells);
        self.space.begin_sweep(kind);
    }

    /// Runs a whole major collection and counts what it leaves, with the `most` objects that keep the most alive.
    pub(crate) fn census(&mut self, cell: &HeapCell, most: usize) -> Census {
        let start = Instant::now();
        if self.marking {
            self.finish_slices(cell);
        }
        self.begin(cell, CollectKind::Major);
        let roots: Vec<_> = self.marker.waiting().collect();
        self.finish(cell);
        self.space.sweep_all(&cell.memory);
        // Half of what the core may still take, so that the program goes on meanwhile.
        let room = cell.memory.limit().saturating_sub(cell.memory.used()) / 2;
        let census = census::take(self, &roots, most, room);
        self.paused(start);
        census
    }

    /// Whether a mark is under way.
    pub(crate) fn is_marking(&self) -> bool {
        self.marking
    }

    /// One step of the work of an idle core; `true` when more remains.
    pub(crate) fn idle_work(&mut self, cell: &HeapCell, budget: Duration) -> bool {
        let start = Instant::now();
        let until = start + budget;
        if self.marking {
            if self.marker.drain(&self.space, &self.types, Some(until)) {
                self.finish_slices(cell);
            }
            self.paused(start);
            return true;
        }
        while self.space.sweep_one(&cell.memory) {
            if Instant::now() >= until {
                return true;
            }
        }
        // Half of what would start a major collection of a busy core. The minor ones since the last major one count what
        // they kept.
        let grown = (self.stats.live_bytes - self.major_live) + cell.allocated.get();
        if grown < self.major_live.max(cell.params.min_threshold) / 2 {
            return false;
        }
        self.begin(cell, CollectKind::Major);
        // What the program allocates during a mark counts as live, so one that has the time ends now.
        if Instant::now() < until && self.marker.drain(&self.space, &self.types, Some(until)) {
            self.finish(cell);
        }
        self.paused(start);
        true
    }
}
