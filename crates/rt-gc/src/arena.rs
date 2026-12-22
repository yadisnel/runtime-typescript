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

/// Memory of an arena.
#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) start: NonNull<u8>,
    /// The bytes with objects, from the start; for the block in use, `Arena::bump` says it.
    pub(crate) filled: usize,
    /// The size of a block of one object; 0 for a shared block of the pool.
    pub(crate) dedicated: usize,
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
    /// The bytes of its objects.
    bytes: Cell<usize>,
    /// The arena that was current when this one started.
    parent: Cell<*const Arena>,
    /// The position in the pool's list of arenas in use.
    pub(crate) at: Cell<usize>,
}

/// Whether a task serves a request, which decides what happens when memory runs out (FR-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    /// Anything else the server does.
    Task,
    /// A request: without memory, it fails alone.
    Request,
}

impl Arena {
    fn new(parent: *const Self) -> Self {
        Self {
            blocks: RefCell::new(Vec::new()),
            bump: Cell::new(std::ptr::null_mut()),
            end: Cell::new(std::ptr::null_mut()),
            current: Cell::new(0),
            bytes: Cell::new(0),
            parent: Cell::new(parent),
            at: Cell::new(0),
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
        let parent = core_ctx::with(|core| core.arena.get().cast::<Self>());
        let arena = with_cell(|cell| cell.pool.borrow_mut().register(Box::new(Self::new(parent))));
        core_ctx::with(|core| core.arena.set(arena.as_ptr().cast_const().cast()));
        ArenaGuard { arena, core: PhantomData }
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
                self.next_block()?;
            }
            let memory = self.bump.get();
            self.bump.set(memory.wrapping_add(size));
            NonNull::new(memory)?
        } else {
            let start = with_cell(|cell| cell.with_pressure(|| cell.pool.borrow_mut().dedicated(size, &cell.memory)))?;
            self.blocks.borrow_mut().push(Block { start, filled: size, dedicated: size });
            start
        };
        // SAFETY: `size` bytes that belong to the arena and to no object yet.
        unsafe { memory.write_bytes(0, size) };
        self.bytes.set(self.bytes.get() + size);
        Some(memory)
    }

    /// Goes on in a new shared block.
    fn next_block(&self) -> Option<()> {
        let (start, size) = with_cell(|cell| {
            let block = cell.with_pressure(|| cell.pool.borrow_mut().shared(&cell.memory));
            block.map(|start| (start, cell.params.arena_block))
        })?;
        self.sync();
        let mut blocks = self.blocks.borrow_mut();
        self.current.set(blocks.len());
        blocks.push(Block { start, filled: 0, dedicated: 0 });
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
        // SAFETY: the guard is the only owner, and the arena is not in the chain any more.
        let arena = unsafe { self.arena.as_ref() };
        let (at, bytes, blocks) = (arena.at.get(), arena.bytes.get(), arena.blocks.take());
        with_cell(|cell| cell.pool.borrow_mut().release(at, bytes, blocks, &cell.memory));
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

/// Puts back the arena and the kind of the code around a task, also when the task panics.
struct Around {
    arena: *const (),
    kind: u32,
}

impl Drop for Around {
    fn drop(&mut self) {
        core_ctx::with(|core| {
            core.arena.set(self.arena);
            core.request.set(self.kind);
        });
    }
}

impl<F> ArenaTask<F> {
    /// Makes `arena` and the task's kind the current ones until the result drops.
    fn step_in(kind: TaskKind, arena: *const Arena) -> Around {
        core_ctx::with(|core| Around {
            arena: core.arena.replace(arena.cast()),
            kind: core.request.replace(u32::from(kind == TaskKind::Request)),
        })
    }
}

impl<F: Future> Future for ArenaTask<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let this = &mut *self;
        let resumed = this.arena.as_ref().map_or(std::ptr::null(), |(_, current)| *current);
        let around = Self::step_in(this.kind, resumed);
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
            let _around = Self::step_in(self.kind, current);
            self.task = None;
            drop(guard);
        }
    }
}
