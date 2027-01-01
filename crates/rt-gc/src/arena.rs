//! Arenas: the memory of a request or task, a chain of blocks where allocation moves a pointer, given
//! back whole when the task ends. The blocks are cut from 1 MiB chunks and kept in the core's pool.
//!
//! An arena belongs to its task. [`ArenaTask`] makes it the current one each time the task runs and puts the previous
//! one back when the task waits, because the tasks of a core run by turns.

use std::cell::Cell;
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
use crate::secret::wipe;

/// The start of each block, which its objects follow: an arena is a list of them.
#[derive(Debug)]
#[repr(C, align(16))]
pub(crate) struct Block {
    /// The block the arena had taken before.
    pub(crate) before: Cell<*const Block>,
    /// The bytes with objects, a multiple of [`OBJECT_ALIGN`], and in its low bits where the memory comes from: the
    /// number of the size of a shared block, or [`DEDICATED`]. For the block in use, `Arena::bump` says the bytes.
    filled: Cell<usize>,
}

/// The bytes at the start of a block that no object takes.
pub(crate) const BLOCK_START: usize = size_of::<Block>();
/// What says of a block that it was taken for one object.
const DEDICATED: usize = OBJECT_ALIGN - 1;
const _: () = assert!(BLOCK_START == OBJECT_ALIGN && LAST_SIZE < DEDICATED);

/// Where the memory of a block comes from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin {
    /// The pool, which cut it in blocks of its size of this number.
    Shared(usize),
    /// Taken for one object of these bytes.
    Dedicated(usize),
}

impl Block {
    /// The bytes with objects.
    fn filled(&self) -> usize {
        self.filled.get() & !DEDICATED
    }

    fn set_filled(&self, filled: usize) {
        self.filled.set(filled | (self.filled.get() & DEDICATED));
    }

    pub(crate) fn origin(&self) -> Origin {
        match self.filled.get() & DEDICATED {
            DEDICATED => Origin::Dedicated(self.filled()),
            number => Origin::Shared(number),
        }
    }

    /// The address of its first object.
    fn first(&self) -> *const u8 {
        std::ptr::from_ref(self).wrapping_add(1).cast()
    }
}

/// The blocks from `last`, the newest one, on.
fn blocks_from<'a>(last: *const Block) -> impl Iterator<Item = &'a Block> {
    // SAFETY: an arena that is alive has its blocks, each one started when it took it.
    let block = |at: *const Block| unsafe { at.as_ref() };
    std::iter::successors(block(last), move |next| block(next.before.get()))
}

/// The memory of one request or task.
#[derive(Debug)]
pub struct Arena {
    /// Its newest block, or null without any.
    blocks: Cell<*const Block>,
    /// The next free byte of the shared block in use, and its end.
    bump: Cell<*mut u8>,
    end: Cell<*mut u8>,
    /// The shared block in use, or null without any.
    current: Cell<*const Block>,
    /// The arena that was current when this one started.
    parent: Cell<*const Arena>,
    /// Its name, from the first time something asks for it.
    pub(crate) id: Cell<ArenaId>,
    /// How many parked turns run in it. While there is one, its memory stays, also when its task has ended.
    pins: Cell<u32>,
    /// The position in the pool's list of arenas in use.
    pub(crate) at: Cell<u32>,
    /// Whether its task has ended.
    pub(crate) has_ended: Cell<bool>,
    /// Whether one of its objects has a secret: its memory is overwritten before it is given back.
    has_secrets: Cell<bool>,
    /// What [`CoreContext::in_request`](core_ctx::CoreContext::in_request) reads for its code.
    request: u32,
    /// The objects that its code allocated in the heap, with those of the arenas started inside it that ended.
    heap_objects: Cell<u64>,
    /// The bytes of the arenas started inside it that ended.
    inner_bytes: Cell<usize>,
    /// The number of the size of the next shared block.
    next: Cell<u8>,
}

/// The name of an arena, for code that goes on later in the arena where it waited: an arena that ended leaves its name
/// to no other one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct ArenaId(pub(crate) u64);

/// Whether a task serves a request, which decides what happens when memory runs out.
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
            blocks: Cell::new(std::ptr::null()),
            bump: Cell::new(std::ptr::null_mut()),
            end: Cell::new(std::ptr::null_mut()),
            current: Cell::new(std::ptr::null()),
            parent: Cell::new(parent),
            at: Cell::new(0),
            id: Cell::new(ArenaId::default()),
            pins: Cell::new(0),
            has_ended: Cell::new(false),
            has_secrets: Cell::new(false),
            request,
            heap_objects: Cell::new(0),
            inner_bytes: Cell::new(0),
            next: Cell::new(0),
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
            let current = unsafe { current.as_ref() }.filter(|arena| holds(arena)).map(|arena| arena.at.get() as usize);
            let position = current.or_else(|| pool.arenas().position(holds));
            position.map_or(ArenaId::default(), |at| pool.name(at))
        })
    }

    /// Notes that the code of the current arena allocated an object in the heap.
    pub(crate) fn count_heap_object() {
        let current = core_ctx::with(|core| core.arena.get().cast::<Self>());
        // SAFETY: as in `try_alloc`.
        if let Some(arena) = unsafe { current.as_ref() } {
            arena.heap_objects.set(arena.heap_objects.get() + 1);
        }
    }

    /// Leaves the figures of an arena that ends to the one it started in. Those of a request, which starts in none, are
    /// counted.
    fn leave_figures(&self) {
        // SAFETY: an arena ends before the one it started in, or `unlink` gave it another one in use.
        let parent = unsafe { self.parent.get().as_ref() };
        if parent.is_none() && self.request == 0 {
            return;
        }
        self.sync();
        let own: usize = blocks_from(self.blocks.get()).map(Block::filled).sum();
        let (bytes, objects) = (own + self.inner_bytes.get(), self.heap_objects.get());
        if let Some(parent) = parent {
            parent.inner_bytes.set(parent.inner_bytes.get() + bytes);
            parent.heap_objects.set(parent.heap_objects.get() + objects);
            return;
        }
        with_cell(|cell| {
            let requests = &mut cell.pool.borrow_mut().requests;
            requests.0.add(bytes as u64);
            requests.1.add(objects);
        });
    }

    /// Notes that the object at `pointer` has a secret.
    pub(crate) fn keep_secret(pointer: *const u8) {
        Self::holding(pointer, |arena| arena.has_secrets.set(true));
    }

    /// Whether the arena of the object at `pointer` has a secret.
    pub(crate) fn has_secret(pointer: *const u8) -> bool {
        Self::holding(pointer, |arena| arena.has_secrets.get()).unwrap_or(false)
    }

    /// Calls `f` with the arena of the object at `pointer`, when it is in one.
    fn holding<R>(pointer: *const u8, f: impl FnOnce(&Self) -> R) -> Option<R> {
        with_cell(|cell| {
            let pool = cell.pool.borrow();
            let holds = |arena: &&Self| arena.each_filled(|start, end| (start..end).contains(&pointer.addr()));
            pool.arenas().find(holds).map(f)
        })
    }

    /// Whether the arena called `id` is in use. The default name is of none.
    #[must_use]
    pub fn is_in_use(id: ArenaId) -> bool {
        with_cell(|cell| cell.pool.borrow().named(id)).is_some()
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
        blocks_from(self.blocks.get()).any(|block| {
            let start = block.first().addr();
            f(start, start + block.filled())
        })
    }

    /// Writes the bump pointer into the block it belongs to.
    fn sync(&self) {
        // SAFETY: a block of this arena.
        if let Some(block) = unsafe { self.current.get().as_ref() } {
            block.set_filled(self.bump.get().addr() - block.first().addr());
        }
    }

    /// The parts of the arena with objects, for the collector.
    pub(crate) fn filled(&self) -> Vec<(*const u8, *const u8)> {
        self.sync();
        let range = |block: &Block| (block.first(), block.first().wrapping_add(block.filled()));
        blocks_from(self.blocks.get()).map(range).collect()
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
            // SAFETY: the pool gives memory for a block with an object of `size` bytes.
            unsafe { self.add(start, size | DEDICATED) };
            // SAFETY: as before.
            unsafe { start.add(BLOCK_START) }
        };
        // SAFETY: `size` bytes that belong to the arena and to no object yet.
        unsafe { memory.write_bytes(0, size) };
        Some(memory)
    }

    /// Starts a block at `start`; `filled` is what its field says. Gives the block.
    ///
    /// # Safety
    ///
    /// `start` is memory for a block, which only this arena has.
    unsafe fn add(&self, start: NonNull<u8>, filled: usize) -> *const Block {
        let block = start.cast::<Block>();
        // SAFETY: the caller's contract; the pool aligns its blocks to `OBJECT_ALIGN` at least.
        unsafe { block.write(Block { before: Cell::new(self.blocks.get()), filled: Cell::new(filled) }) };
        self.blocks.set(block.as_ptr());
        block.as_ptr()
    }

    /// Goes on in a new shared block, of the first size from the next one on where an object of `needed` bytes fits.
    fn next_block(&self, needed: usize) -> Option<()> {
        let (start, number, size) = with_cell(|cell| {
            let wanted = cell.pool.borrow().size_for(self.next.get().into(), needed + BLOCK_START);
            let next = u8::try_from((wanted + 1).min(LAST_SIZE)).expect("few sizes");
            self.next.set(next);
            let take = || cell.pool.borrow_mut().shared(wanted, needed + BLOCK_START, &cell.memory);
            let block = cell.with_pressure(take);
            block.map(|(start, number)| (start, number, cell.pool.borrow().size(number)))
        })?;
        self.sync();
        // SAFETY: the pool has given this block to the arena.
        self.current.set(unsafe { self.add(start, number) });
        self.bump.set(start.as_ptr().wrapping_add(BLOCK_START));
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
        unsafe { self.arena.as_ref() }.leave_figures();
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

/// Overwrites the objects of the blocks from `last`, the newest one of an arena that no code uses any more, on.
fn wipe_blocks(last: *const Block) {
    let mut next = NonNull::new(last.cast_mut());
    while let Some(block) = next {
        // SAFETY: a block of the arena, which nothing has given back yet, and its objects, which follow it.
        unsafe {
            next = NonNull::new(block.as_ref().before.get().cast_mut());
            wipe(block.add(1).cast(), block.as_ref().filled());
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
    arena.sync();
    if arena.has_secrets.get() {
        wipe_blocks(arena.blocks.get());
    }
    let bytes = blocks_from(arena.blocks.get()).map(Block::filled).sum();
    with_cell(|cell| cell.pool.borrow_mut().release(arena.at.get(), bytes, arena.blocks.get(), &cell.memory));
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
