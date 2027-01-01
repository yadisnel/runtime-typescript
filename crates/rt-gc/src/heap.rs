//! The heap of the current core: allocation, and the public functions of the collector, whose steps are in
//! `collect.rs`.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::time::Duration;

use crate::arena::Arena;
use crate::cells::Cells;
use crate::census::Census;
use crate::collect::Collector;
use crate::core_ctx;
use crate::finalize::Finalizer;
use crate::header::{Header, Region};
use crate::memory::Memory;
use crate::object::set_header;
use crate::oom::OutOfMemory;
use crate::params::{CHUNK_SIZE, GcParams, SMALL_MAX};
use crate::parked::ParkedStack;
use crate::pool::Pool;
use crate::roots::{RootHandle, RootSource};
use crate::run::CollectKind;
use crate::size_class::{class_of, class_size};
use crate::stats::HeapStats;

/// What `RT_CORE` points to: the heap and the arenas of a core, each borrowed on its own, because a collection reads
/// the arenas.
#[derive(Debug)]
pub(crate) struct HeapCell {
    pub(crate) params: GcParams,
    pub(crate) memory: Memory,
    pub(crate) cells: Cells,
    pub(crate) collector: RefCell<Collector>,
    pub(crate) pool: RefCell<Pool>,
    /// The stacks that wait.
    pub(crate) stacks: RefCell<Vec<ParkedStack>>,
    /// The bytes allocated since the last collection, and how many start the next one.
    pub(crate) allocated: Cell<usize>,
    pub(crate) threshold: Cell<usize>,
}

/// Runs `f` on the heap of the current core.
///
/// # Panics
///
/// When the core has no heap.
pub(crate) fn with_cell<R>(f: impl FnOnce(&HeapCell) -> R) -> R {
    let cell = core_ctx::with(|core| core.heap.get().cast::<HeapCell>());
    // SAFETY: null, or the box `init_core` leaked, which `drop_core` frees after it cleared the pointer.
    f(unsafe { cell.as_ref() }.expect("the current thread has no heap: Heap::init_core was not called"))
}

/// The bytes that the program allocates in the heap before a collection for a spare object is worth its time.
const WORTH_COLLECTING: usize = CHUNK_SIZE;

/// Whether the program can go on without an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Whole,
    Spare,
}

impl HeapCell {
    /// [`HeapCell::with_pressure`], which for a spare object collects only when it may find something: a loop that asks
    /// for one in a full core would read the whole heap each time.
    fn with_need<T>(&self, need: Need, mut take: impl FnMut() -> Option<T>) -> Option<T> {
        if need == Need::Whole || self.allocated.get() >= WORTH_COLLECTING {
            return self.with_pressure(take);
        }
        take().or_else(|| {
            // What the last collection found dead and nobody has asked for yet.
            self.collector.borrow_mut().space.sweep_all(&self.memory);
            self.pool.borrow_mut().trim(&self.memory);
            take()
        })
    }

    /// Runs `take`; when it finds no memory, collects everything, gives back what is empty and runs it again.
    pub(crate) fn with_pressure<T>(&self, mut take: impl FnMut() -> Option<T>) -> Option<T> {
        take().or_else(|| {
            // A mark under way keeps what died since it started, so one more collection may follow its end.
            let was_marking = self.collector.borrow().is_marking();
            self.collect_all();
            take().or_else(|| {
                was_marking.then(|| self.collect_all())?;
                take()
            })
        })
    }

    /// Collects everything and gives back what is empty.
    fn collect_all(&self) {
        let mut collector = self.collector.borrow_mut();
        collector.collect(self, CollectKind::Major);
        collector.space.sweep_all(&self.memory);
        drop(collector);
        self.pool.borrow_mut().trim(&self.memory);
    }
}

/// The heap of the current core.
#[derive(Debug)]
pub struct Heap;

impl Heap {
    /// Makes the heap of the current core, which may take `limit_bytes` with its arenas, with the default parameters
    /// and those of the environment.
    ///
    /// # Panics
    ///
    /// When the core has a heap.
    pub fn init_core(core: u32, limit_bytes: usize) {
        Self::init_core_with(core, limit_bytes, GcParams::from_env(|name| std::env::var(name).ok()));
    }

    /// [`Heap::init_core`] with other parameters.
    ///
    /// # Panics
    ///
    /// When the core has a heap or a parameter has no meaning.
    pub fn init_core_with(core: u32, limit_bytes: usize, params: GcParams) {
        params.check();
        let cell = Box::new(HeapCell {
            params,
            memory: Memory::new(limit_bytes),
            cells: Cells::new(),
            collector: RefCell::new(Collector::new(params.verify)),
            pool: RefCell::new(Pool::new(params.arena_block)),
            stacks: RefCell::default(),
            allocated: Cell::new(0),
            threshold: Cell::new(params.threshold(0)),
        });
        core_ctx::with(|context| {
            assert!(!context.has_heap(), "the core {core} has a heap");
            context.set_core_id(core);
            context.heap.set(Box::into_raw(cell).cast_const().cast());
        });
    }

    /// Ends the heap of the current core and gives its memory back; the finalizers that did not run do not run.
    ///
    /// # Panics
    ///
    /// When the core has no heap or an arena is in use.
    pub fn drop_core() {
        with_cell(|cell| {
            cell.pool.borrow_mut().clear(&cell.memory);
            cell.collector.borrow_mut().space.clear(&cell.memory);
        });
        core_ctx::with(|core| {
            let cell = core.heap.replace(std::ptr::null()).cast::<HeapCell>().cast_mut();
            core.arena_lo.set(0);
            core.arena_span.set(0);
            core.marking.set(0);
            // SAFETY: the box `init_core` leaked; nothing refers to it now that the context does not.
            drop(unsafe { Box::from_raw(cell) });
        });
    }

    /// Says where the stack of the running code starts, its highest address, and gives the previous one. The runtime
    /// calls it when the core starts and each time it changes stacks; without a stack (null) only the root sources and
    /// the handles keep objects alive.
    ///
    /// # Safety
    ///
    /// Until the next call, the memory from the stack pointer up to `base` is the stack of the running code.
    pub unsafe fn set_stack(base: *const u8) -> *const u8 {
        core_ctx::with(|core| core.stack_base.replace(base))
    }

    /// Adds a function that reports roots of this core at every collection.
    pub fn add_root_source(source: RootSource) {
        with_cell(|cell| cell.collector.borrow_mut().sources.push(source));
    }

    /// Allocates a zeroed object of `size` bytes, header included. It may collect.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core's limit leaves no room, also after a collection.
    pub fn try_alloc(type_id: u32, size: usize) -> Result<NonNull<u8>, OutOfMemory> {
        with_cell(|cell| cell.alloc(type_id, size.max(size_of::<Header>()), Need::Whole)).ok_or(OutOfMemory { size })
    }

    /// [`Heap::try_alloc`] for an object that the program can do without, such as the stack of an error: a core without
    /// memory collects for it only when the program has allocated enough since the last collection.
    #[must_use]
    pub fn try_alloc_spare(type_id: u32, size: usize) -> Option<NonNull<u8>> {
        with_cell(|cell| cell.alloc(type_id, size.max(size_of::<Header>()), Need::Spare))
    }

    /// [`Heap::try_alloc`] for callers that cannot go on without memory.
    ///
    /// # Panics
    ///
    /// When there is no memory.
    #[must_use]
    pub fn alloc(type_id: u32, size: usize) -> NonNull<u8> {
        Self::try_alloc(type_id, size).unwrap_or_else(|error| panic!("{error}"))
    }

    /// Collects now, and runs the finalizers of what it found dead.
    pub fn collect(kind: CollectKind) {
        with_cell(|cell| cell.collector.borrow_mut().collect(cell, kind));
        Self::run_finalizers();
    }

    /// Collects, and counts the live objects of each type and the `most` objects that keep the most alive. The core does
    /// nothing else meanwhile, which takes a time in proportion to its heap.
    #[must_use]
    pub fn census(most: usize) -> Census {
        let census = with_cell(|cell| cell.collector.borrow_mut().census(cell, most));
        Self::run_finalizers();
        census
    }

    /// Works on the collection while the core is idle, for `budget` at most: marking, sweeping and finalizers. `true`
    /// when work remains.
    pub fn idle_work(budget: Duration) -> bool {
        let more = with_cell(|cell| cell.collector.borrow_mut().idle_work(cell, budget));
        Self::run_finalizers();
        more
    }

    /// Runs the finalizers of the objects found dead and gives how many there were. A collection that an allocation
    /// starts leaves them for the end of the task, so that they never run in the middle of the program's code.
    pub fn run_finalizers() -> usize {
        let set_running =
            |on| with_cell(|cell| std::mem::replace(&mut cell.collector.borrow_mut().finalizers.running, on));
        if set_running(true) {
            return 0;
        }
        let mut count = 0;
        while let Some((object, finalizer)) = with_cell(|cell| cell.collector.borrow_mut().finalizers.next()) {
            // The object is out of the list, so it is a root of its own while its finalizer runs.
            let _alive = Self::root(object);
            finalizer(object);
            count += 1;
        }
        set_running(false);
        count
    }

    /// Runs `finalizer` once, on this core, after a collection finds `object` dead.
    ///
    /// # Panics
    ///
    /// When `object` is not an object of this core's heap.
    pub fn register_finalizer(object: NonNull<u8>, finalizer: Finalizer) {
        with_cell(|cell| {
            let collector = &mut *cell.collector.borrow_mut();
            assert!(collector.space.holds(object), "{object:p} is no object of the heap");
            collector.finalizers.add(object, finalizer);
        });
    }

    /// Keeps `object` alive until the handle drops. An object of an arena or of read-only memory needs no handle, and
    /// one for it does nothing.
    ///
    /// # Panics
    ///
    /// When `object` points into the heap but not to the start of an object.
    #[must_use]
    pub fn root(object: NonNull<u8>) -> RootHandle {
        let at = with_cell(|cell| {
            let collector = &mut *cell.collector.borrow_mut();
            collector.space.holds(object).then(|| collector.handles.add(object))
        });
        RootHandle { object, at, core: PhantomData }
    }

    /// The memory that the core may take.
    ///
    /// # Panics
    ///
    /// When the core has no heap.
    #[must_use]
    pub fn limit() -> usize {
        with_cell(|cell| cell.memory.limit())
    }

    /// The figures of the core.
    #[must_use]
    pub fn stats() -> HeapStats {
        with_cell(|cell| {
            let (collector, pool) = (cell.collector.borrow(), cell.pool.borrow());
            HeapStats {
                heap_bytes: collector.space.bytes + cell.cells.taken_bytes(),
                allocated_bytes: collector.stats.allocated_bytes + cell.allocated.get() as u64,
                reserved_bytes: cell.memory.used(),
                arena_bytes: pool.finished,
                request_arena_bytes: pool.requests.0,
                request_objects: pool.requests.1,
                arenas: pool.arenas().len(),
                ..collector.stats
            }
        })
    }
}

impl Drop for RootHandle {
    fn drop(&mut self) {
        if let Some(at) = self.at {
            with_cell(|cell| cell.collector.borrow_mut().handles.remove(at));
        }
    }
}

impl HeapCell {
    #[inline]
    fn alloc(&self, type_id: u32, size: usize, need: Need) -> Option<NonNull<u8>> {
        if self.allocated.get() >= self.threshold.get() {
            self.collect_next();
        }
        if size > SMALL_MAX {
            return self.alloc_large(type_id, size, need);
        }
        let class = class_of(size);
        let object = match self.cells.take(class) {
            Some(object) => object,
            None => self.refill(class, need)?,
        };
        // SAFETY: a new cell of the class.
        unsafe { clear(object, class_size(class)) };
        // The collector's bits say the size class, from 1; 0 is a large object. There are 56 classes.
        self.begin_object(object, class_size(class), type_id, u16::try_from(class + 1).unwrap_or(0));
        Some(object)
    }

    #[cold]
    fn collect_next(&self) {
        self.collector.borrow_mut().on_threshold(self);
    }

    #[cold]
    fn refill(&self, class: usize, need: Need) -> Option<NonNull<u8>> {
        self.with_need(need, || self.collector.borrow_mut().space.refill(class, &self.cells, &self.memory))
    }

    #[cold]
    fn alloc_large(&self, type_id: u32, size: usize, need: Need) -> Option<NonNull<u8>> {
        let (object, cell) =
            self.with_need(need, || self.collector.borrow_mut().space.take_large(size, &self.memory))?;
        // SAFETY: a new cell of `cell` bytes, which nothing uses.
        unsafe { object.write_bytes(0, cell) };
        self.begin_object(object, cell, type_id, 0);
        Some(object)
    }

    /// Counts a new object of `cell` bytes and writes its header.
    #[inline]
    fn begin_object(&self, object: NonNull<u8>, cell: usize, type_id: u32, class: u16) {
        self.allocated.set(self.allocated.get() + cell);
        Arena::count_heap_object();
        // SAFETY: a new cell, which nothing uses.
        unsafe { set_header(object, Header::new(type_id, Region::Heap).with_collector_bits(class)) };
    }
}

/// Clears a cell of `size` bytes, a multiple of 16. The small ones, which are most,
/// take a few stores that may overlap instead of a call.
///
/// # Safety
///
/// `cell` has `size` writable bytes, at least 16.
#[inline]
unsafe fn clear(cell: NonNull<u8>, size: usize) {
    const SMALL: usize = size_of::<[u128; 4]>();
    let parts = |part: usize| [0, part.min(size - part), (2 * part).min(size - part), size - part];
    // SAFETY: every part is inside the cell, whose bytes the caller gives.
    unsafe {
        if size <= SMALL {
            for at in parts(16) {
                cell.add(at).cast::<[u8; 16]>().write_unaligned([0; 16]);
            }
        } else if size <= 2 * SMALL {
            for at in parts(32) {
                cell.add(at).cast::<[u8; 32]>().write_unaligned([0; 32]);
            }
        } else {
            cell.write_bytes(0, size);
        }
    }
}
