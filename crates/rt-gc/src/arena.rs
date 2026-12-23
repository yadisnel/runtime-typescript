//! Arenas (FR-008, FR-009): the memory of a request or task, a chain of blocks where allocation moves a pointer, given
//! back whole when the task ends. The blocks are cut from 1 MiB chunks and kept in the core's pool.
//!
//! An arena belongs to its task. [`ArenaTask`] makes it the current one each time the task runs and puts the previous
//! one back when the task waits, because the tasks of a core run by turns.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::ptr::NonNull;
use std::task::{Context, Poll};

use crate::core_ctx;
use crate::header::{Header, Region};
use crate::heap::{Heap, with_cell};
use crate::object::{OBJECT_ALIGN, set_header};
use crate::oom::OutOfMemory;
use crate::params::ARENA_SHARED_MAX;
use crate::pool::LAST_SIZE;

/// Memory of an arena.
#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) start: NonNull<u8>,
    /// The bytes with objects, from the start; for the block in use, `Arena::bump` says it.
    pub(crate) filled: usize,
    pub(crate) origin: Origin,
}

/// Where the memory of a block comes from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin {
    /// The pool, which cut it in blocks of its size of this number.
    Shared(usize),
    /// Taken for one object of these bytes.
    Dedicated(usize),
}

/// The memory of one request or task.
#[derive(Debug)]
pub struct Arena {
    blocks: RefCell<Vec<Block>>,
    /// The next free byte of the shared block in use, and its end.
    bump: Cell<*mut u8>,
    end: Cell<*mut u8>,
    /// The position in `blocks` of the shared block in use.
    current: Cell<usize>,
    /// The number of the size of the next shared block (FR-008).
    next: Cell<usize>,
    /// The bytes of its objects.
    bytes: Cell<usize>,
    /// The arena that was current when this one started.
    parent: Cell<*const Arena>,
    /// The position in the pool's list of arenas in use.
    pub(crate) at: Cell<usize>,
    /// Its name, from the first time something asks for it.
    pub(crate) id: Cell<ArenaId>,
    /// How many parked turns run in it. While there is one, its memory stays, also when its task has ended.
    pins: Cell<u32>,
    /// Whether its task has ended.
    pub(crate) has_ended: Cell<bool>,
    /// What [`CoreContext::in_request`](core_ctx::CoreContext::in_request) reads for its code.
    request: u32,
}

/// The name of an arena, for code that goes on later in the arena where it waited: an arena that ended leaves its name
/// to no other one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct ArenaId(pub(crate) u64);

/// Whether a task serves a request, which decides what happens when memory runs out (FR-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// Anything else the server does.
    Task,
    /// A request: without memory, it fails alone.
    Request,
}

impl Arena {
    fn new(parent: *const Self, request: u32) -> Self {
        Self {
            blocks: RefCell::new(Vec::new()),
            bump: Cell::new(std::ptr::null_mut()),
            end: Cell::new(std::ptr::null_mut()),
            current: Cell::new(0),
            next: Cell::new(0),
            bytes: Cell::new(0),
            parent: Cell::new(parent),
            at: Cell::new(0),
            id: Cell::new(ArenaId::default()),
            pins: Cell::new(0),
            has_ended: Cell::new(false),
            request,
        }
    }

    /// Starts an arena for the code that runs until the guard drops; the arenas started inside end before it. Code that
    /// waits in between runs in an [`ArenaTask`].
    ///
    /// # Panics
    ///
    /// When the core has no heap.
    #[must_use]
    pub fn enter() -> ArenaGuard {
        let (parent, request) = core_ctx::with(|core| (core.arena.get().cast::<Self>(), core.request.get()));
        let arena = with_cell(|cell| cell.pool.borrow_mut().register(Box::new(Self::new(parent, request))));
        core_ctx::with(|core| core.arena.set(arena.as_ptr().cast_const().cast()));
        ArenaGuard { arena, core: PhantomData }
    }

    /// Keeps the current arena, and those that were current when it started, until the result drops.
    #[must_use]
    pub fn pin_current() -> ArenaPins {
        let mut next = core_ctx::with(|core| core.arena.get().cast::<Self>());
        let mut pinned = Vec::new();
        // SAFETY: the arenas of the chain are alive: each one ends before the one it started in, or has a pin.
        while let Some(arena) = unsafe { next.as_ref() } {
            arena.pins.set(arena.pins.get() + 1);
            pinned.push(NonNull::from(arena));
            next = arena.parent.get();
        }
        ArenaPins(pinned)
    }

    /// Runs `task` with an arena of its own, released when the task ends or is dropped.
    pub fn run<F: Future>(kind: TaskKind, task: F) -> ArenaTask<F> {
        ArenaTask { task: Some(Box::pin(task)), kind, arena: None }
    }

    /// Allocates a zeroed object of `size` bytes, header included, in the current arena, or in the heap without one.
    ///
    /// # Errors
    ///
    /// [`OutOfMemory`] when the core's limit leaves no room, also after a collection.
    pub fn try_alloc(type_id: u32, size: usize) -> Result<NonNull<u8>, OutOfMemory> {
        let current = core_ctx::with(|core| core.arena.get().cast::<Self>());
        // SAFETY: the current arena is alive until its guard drops, and that makes another one current.
        let Some(arena) = (unsafe { current.as_ref() }) else { return Heap::try_alloc(type_id, size) };
        let object = arena.take(size.max(size_of::<Header>())).ok_or(OutOfMemory { size })?;
        // SAFETY: new, aligned memory of the arena.
        unsafe { set_header(object, Header::new(type_id, Region::Arena)) };
        Ok(object)
    }

    /// [`Arena::try_alloc`] for callers that cannot go on without memory.
    ///
    /// # Panics
    ///
    /// When there is no memory.
    #[must_use]
    pub fn alloc(type_id: u32, size: usize) -> NonNull<u8> {
        Self::try_alloc(type_id, size).unwrap_or_else(|error| panic!("{error}"))
    }

    /// Whether `pointer` is inside an arena block of the core.
    #[must_use]
    pub fn contains(pointer: *const u8) -> bool {
        with_cell(|cell| cell.pool.borrow().contains(pointer.addr()))
    }

    /// Whether `pointer` is in the current arena, whose objects live as long as what the arena gets next.
    #[must_use]
    pub fn current_holds(pointer: *const u8) -> bool {
        let current = core_ctx::with(|core| core.arena.get().cast::<Self>());
        // SAFETY: as in `try_alloc`.
        let Some(arena) = (unsafe { current.as_ref() }) else { return false };
        arena.each_filled(|start, end| (start..end).contains(&pointer.addr()))
    }

    /// The name of the arena that has `pointer`; the default one, which is of no arena, for any other address.
    #[must_use]
    pub fn id_of(pointer: *const u8) -> ArenaId {
        with_cell(|cell| {
            let mut pool = cell.pool.borrow_mut();
            if !pool.contains(pointer.addr()) {
                return ArenaId::default();
            }
            let holds = |arena: &Self| arena.each_filled(|start, end| (start..end).contains(&pointer.addr()));
            let current = core_ctx::with(|core| core.arena.get().cast::<Self>());
            // SAFETY: as in `try_alloc`.
            let current = unsafe { current.as_ref() }.filter(|arena| holds(arena)).map(|arena| arena.at.get());
            let position = current.or_else(|| pool.arenas().position(holds));
            position.map_or(ArenaId::default(), |at| pool.name(at))
        })
    }

    /// Runs `f` in the arena called `id`, or without one for the default name, and then puts the current one back.
    /// Gives nothing, and does not run it, when that arena has ended.
    pub fn resume<R>(id: ArenaId, f: impl FnOnce() -> R) -> Option<R> {
        let mut to = Around { arena: std::ptr::null(), request: 0 };
        if id != ArenaId::default() {
            let arena = with_cell(|cell| cell.pool.borrow().named(id))?;
            // SAFETY: the pool has a name only for an arena in use.
            to = Around { arena: arena.as_ptr().cast_const().cast(), request: unsafe { arena.as_ref() }.request };
        }
        let _around = to.step_in();
        Some(f())
    }

    /// Calls `f` with the bytes in use of each block until it answers `true`; whether it did.
    fn each_filled(&self, mut f: impl FnMut(usize, usize) -> bool) -> bool {
        self.sync();
        self.blocks.borrow().iter().any(|block| {
            let start = block.start.addr().get();
            f(start, start + block.filled)
        })
    }

    /// Writes the bump pointer into the block it belongs to.
    fn sync(&self) {
        if let Some(block) = self.blocks.borrow_mut().get_mut(self.current.get()).filter(|_| !self.bump.get().is_null())
        {
            block.filled = self.bump.get().addr() - block.start.addr().get();
        }
    }

    /// The parts of the arena with objects, for the collector.
    pub(crate) fn filled(&self) -> Vec<(*const u8, *const u8)> {
        self.sync();
        let range = |block: &Block| {
            let start = block.start.as_ptr().cast_const();
            (start, start.wrapping_add(block.filled))
        };
        self.blocks.borrow().iter().map(range).collect()
    }

    /// Zeroed memory of `size` bytes.
    fn take(&self, size: usize) -> Option<NonNull<u8>> {
        let size = size.checked_next_multiple_of(OBJECT_ALIGN)?;
        let memory = if size <= ARENA_SHARED_MAX {
            if self.end.get().addr() - self.bump.get().addr() < size {
                self.next_block(size)?;
            }
            let memory = self.bump.get();
            self.bump.set(memory.wrapping_add(size));
            NonNull::new(memory)?
        } else {
            let start = with_cell(|cell| cell.with_pressure(|| cell.pool.borrow_mut().dedicated(size, &cell.memory)))?;
            self.add(Block { start, filled: size, origin: Origin::Dedicated(size) });
            start
        };
        // SAFETY: `size` bytes that belong to the arena and to no object yet.
        unsafe { memory.write_bytes(0, size) };
        self.bytes.set(self.bytes.get() + size);
        Some(memory)
    }

    /// Notes a new block. The arena of most requests has one, so the list has no room for more until there is another.
    fn add(&self, block: Block) {
        let mut blocks = self.blocks.borrow_mut();
        if blocks.is_empty() {
            blocks.reserve_exact(1);
        }
        blocks.push(block);
    }

    /// Goes on in a new shared block, of the first size from the next one on where an object of `needed` bytes fits.
    fn next_block(&self, needed: usize) -> Option<()> {
        let (start, number, size) = with_cell(|cell| {
            let wanted = cell.pool.borrow().size_for(self.next.get(), needed);
            self.next.set((wanted + 1).min(LAST_SIZE));
            let block = cell.with_pressure(|| cell.pool.borrow_mut().shared(wanted, needed, &cell.memory));
            block.map(|(start, number)| (start, number, cell.pool.borrow().size(number)))
        })?;
        self.sync();
        self.current.set(self.blocks.borrow().len());
        self.add(Block { start, filled: 0, origin: Origin::Shared(number) });
        self.bump.set(start.as_ptr());
        self.end.set(start.as_ptr().wrapping_add(size));
        Some(())
    }
}

/// Ends its arena when it drops.
#[derive(Debug)]
pub struct ArenaGuard {
    arena: NonNull<Arena>,
    /// The arena belongs to the core that started it.
    core: PhantomData<*const ()>,
}

impl ArenaGuard {
    /// Takes the arena out of the chain of current ones: it is the current one, or one started inside it is.
    fn unlink(&self) {
        // SAFETY: the guard's arena and those started inside it are alive.
        let parent = unsafe { self.arena.as_ref() }.parent.get();
        core_ctx::with(|core| {
            let mut inner = core.arena.get().cast::<Arena>();
            if std::ptr::eq(inner, self.arena.as_ptr()) {
                core.arena.set(parent.cast());
                return;
            }
            // SAFETY: each arena of the chain is alive.
            while let Some(arena) = unsafe { inner.as_ref() } {
                if std::ptr::eq(arena.parent.get(), self.arena.as_ptr()) {
                    arena.parent.set(parent);
                    return;
                }
                inner = arena.parent.get();
            }
        });
    }
}

impl Drop for ArenaGuard {
    fn drop(&mut self) {
        self.unlink();
        // SAFETY: the guard's arena is alive until `release`.
        let pins = unsafe {
            self.arena.as_ref().has_ended.set(true);
            self.arena.as_ref().pins.get()
        };
        if pins == 0 {
            // SAFETY: the arena is not in the chain any more, and no parked turn runs in it.
            unsafe { release(self.arena) };
        }
    }
}

/// Gives back the memory of an arena that has ended.
///
/// # Safety
///
/// The arena is alive, and no code uses it any more.
unsafe fn release(arena: NonNull<Arena>) {
    // SAFETY: the caller's contract; the reference is not used after the pool frees the arena.
    let arena = unsafe { arena.as_ref() };
    let (at, bytes, blocks) = (arena.at.get(), arena.bytes.get(), arena.blocks.take());
    with_cell(|cell| cell.pool.borrow_mut().release(at, bytes, blocks, &cell.memory));
}

/// Keeps the memory of the arenas of a parked turn until it drops.
#[derive(Debug, Default)]
pub struct ArenaPins(Vec<NonNull<Arena>>);

impl Drop for ArenaPins {
    fn drop(&mut self) {
        for arena in &self.0 {
            // SAFETY: the pin has kept it.
            let is_over = unsafe {
                let arena = arena.as_ref();
                arena.pins.set(arena.pins.get() - 1);
                arena.pins.get() == 0 && arena.has_ended.get()
            };
            if is_over {
                // SAFETY: its task has ended, and this was the last turn that ran in it.
                unsafe { release(*arena) };
            }
        }
    }
}

/// A task with an arena of its own.
#[derive(Debug)]
pub struct ArenaTask<F> {
    /// Dropped before the arena, inside it.
    task: Option<Pin<Box<F>>>,
    kind: TaskKind,
    /// Its arena, from the first time it runs, and the one that was current when it last waited: its own or one it
    /// started.
    arena: Option<(ArenaGuard, *const Arena)>,
}

/// The arena and the kind of some code.
struct Around {
    arena: *const (),
    request: u32,
}

/// Puts back the arena and the kind of the code around, also when the code inside panics.
struct PutBack(Around);

impl Around {
    fn of(kind: TaskKind, arena: *const Arena) -> Self {
        Self { arena: arena.cast(), request: u32::from(kind == TaskKind::Request) }
    }

    /// Makes them the current ones until the result drops.
    fn step_in(self) -> PutBack {
        core_ctx::with(|core| {
            PutBack(Self { arena: core.arena.replace(self.arena), request: core.request.replace(self.request) })
        })
    }
}

impl Drop for PutBack {
    fn drop(&mut self) {
        core_ctx::with(|core| {
            core.arena.set(self.0.arena);
            core.request.set(self.0.request);
        });
    }
}

impl<F: Future> Future for ArenaTask<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let this = &mut *self;
        let resumed = this.arena.as_ref().map_or(std::ptr::null(), |(_, current)| *current);
        let around = Around::of(this.kind, resumed).step_in();
        let (guard, current) = this.arena.get_or_insert_with(|| (Arena::enter(), std::ptr::null()));
        // A task that panics has ended the arenas it started.
        *current = guard.arena.as_ptr().cast_const();
        let task = this.task.as_mut().expect("a task that ended is polled again");
        let result = task.as_mut().poll(context);
        *current = core_ctx::with(|core| core.arena.get().cast());
        if result.is_ready() {
            // The task's values go before their arena, while it is the current one.
            this.task = None;
            this.arena = None;
        }
        drop(around);
        result
    }
}

impl<F> Drop for ArenaTask<F> {
    fn drop(&mut self) {
        if let Some((guard, current)) = self.arena.take() {
            let _around = Around::of(self.kind, current).step_in();
            self.task = None;
            drop(guard);
        }
    }
}
