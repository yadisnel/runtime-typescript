//! The arena memory of a core (FR-008): the chunks its shared blocks are cut from, the free blocks, the blocks of one
//! object and the arenas in use.

use std::alloc::Layout;
use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;

use crate::arena::{Arena, ArenaId, Block};
use crate::chunk_map::ChunkMap;
use crate::core_ctx;
use crate::memory::Memory;
use crate::object::OBJECT_ALIGN;
use crate::params::CHUNK_SIZE;
use crate::stats::Histogram;

/// The arenas of a core and their memory.
#[derive(Debug)]
pub(crate) struct Pool {
    /// The size of a shared block.
    block: usize,
    chunks: Vec<NonNull<u8>>,
    /// The addresses of `chunks`.
    map: ChunkMap,
    /// Shared blocks no arena uses.
    free: Vec<NonNull<u8>>,
    /// The start and size of every block of one object.
    dedicated: BTreeMap<usize, usize>,
    arenas: Vec<NonNull<Arena>>,
    /// The arenas in use that have a name, by name.
    named: BTreeMap<u64, NonNull<Arena>>,
    /// The last name given.
    last_name: u64,
    /// The bytes of each finished arena.
    pub(crate) finished: Histogram,
}

fn chunk_layout() -> Layout {
    Layout::from_size_align(CHUNK_SIZE, CHUNK_SIZE).expect("1 MiB at a multiple of itself")
}

impl Pool {
    pub(crate) fn new(block: usize) -> Self {
        Self {
            block,
            chunks: Vec::new(),
            map: ChunkMap::default(),
            free: Vec::new(),
            dedicated: BTreeMap::new(),
            arenas: Vec::new(),
            named: BTreeMap::new(),
            last_name: 0,
            finished: Histogram::default(),
        }
    }

    /// Takes in a new arena.
    pub(crate) fn register(&mut self, arena: Box<Arena>) -> NonNull<Arena> {
        arena.at.set(self.arenas.len());
        let arena = NonNull::from(Box::leak(arena));
        self.arenas.push(arena);
        arena
    }

    /// The arenas in use.
    pub(crate) fn arenas(&self) -> impl ExactSizeIterator<Item = &Arena> {
        // SAFETY: an arena stays in the list until `release` frees it, which needs the pool for itself.
        self.arenas.iter().map(|arena| unsafe { arena.as_ref() })
    }

    /// The name of the arena at `at`, which gets one the first time.
    pub(crate) fn name(&mut self, at: usize) -> ArenaId {
        let arena = self.arenas[at];
        // SAFETY: an arena of the list is alive.
        let id = &unsafe { arena.as_ref() }.id;
        if id.get() == ArenaId::default() {
            self.last_name += 1;
            id.set(ArenaId(self.last_name));
            self.named.insert(self.last_name, arena);
        }
        id.get()
    }

    /// The arena in use called `id`, whose task has not ended.
    pub(crate) fn named(&self, id: ArenaId) -> Option<NonNull<Arena>> {
        // SAFETY: an arena with a name is alive.
        self.named.get(&id.0).copied().filter(|arena| !unsafe { arena.as_ref() }.has_ended.get())
    }

    /// Ends the arena at `at`, whose blocks these are: one step per block, whatever is in them.
    pub(crate) fn release(&mut self, at: usize, bytes: usize, blocks: Vec<Block>, memory: &Memory) {
        let arena = self.arenas.swap_remove(at);
        if let Some(moved) = self.arenas.get(at) {
            // SAFETY: an arena of the list is alive.
            unsafe { moved.as_ref() }.at.set(at);
        }
        // SAFETY: it is alive until the next line.
        self.named.remove(&unsafe { arena.as_ref() }.id.get().0);
        // SAFETY: `register` leaked this box, and the list, which had the only copy of the pointer besides the guard
        // that is dropping, does not have it any more.
        drop(unsafe { Box::from_raw(arena.as_ptr()) });
        self.finished.add(bytes as u64);
        for block in blocks {
            if block.dedicated == 0 {
                self.free.push(block.start);
                continue;
            }
            self.dedicated.remove(&block.start.addr().get());
            let layout = dedicated_layout(block.dedicated).expect("the layout it was taken with");
            // SAFETY: `dedicated` took it with this layout, and its arena is over.
            unsafe { memory.give(block.start, layout) };
        }
    }

    /// A shared block, not cleared.
    pub(crate) fn shared(&mut self, memory: &Memory) -> Option<NonNull<u8>> {
        if self.free.is_empty() {
            let chunk = memory.take(chunk_layout())?;
            self.map.insert(chunk.addr().get(), 0);
            self.chunks.push(chunk);
            widen_range(chunk, CHUNK_SIZE);
            // SAFETY: each block is inside the chunk.
            self.free.extend((0..CHUNK_SIZE / self.block).rev().map(|i| unsafe { chunk.add(i * self.block) }));
        }
        self.free.pop()
    }

    /// A block of one object of `size` bytes, not cleared.
    pub(crate) fn dedicated(&mut self, size: usize, memory: &Memory) -> Option<NonNull<u8>> {
        let start = memory.take(dedicated_layout(size)?)?;
        self.dedicated.insert(start.addr().get(), size);
        widen_range(start, size);
        Some(start)
    }

    /// Whether `address` is in arena memory of the core.
    pub(crate) fn contains(&self, address: usize) -> bool {
        self.map.get(address).is_some()
            || self.dedicated.range(..=address).next_back().is_some_and(|(start, size)| address - start < *size)
    }

    /// Gives back the chunks that no arena uses.
    pub(crate) fn trim(&mut self, memory: &Memory) {
        let chunk_of = |block: &NonNull<u8>| block.addr().get() / CHUNK_SIZE;
        let mut free_blocks = BTreeMap::<usize, usize>::new();
        for block in &self.free {
            *free_blocks.entry(chunk_of(block)).or_default() += 1;
        }
        let whole = CHUNK_SIZE / self.block;
        let unused: BTreeSet<usize> = free_blocks.into_iter().filter(|(_, n)| *n == whole).map(|(c, _)| c).collect();
        self.free.retain(|block| !unused.contains(&chunk_of(block)));
        let (gone, kept): (Vec<_>, Vec<_>) = self.chunks.iter().partition(|chunk| unused.contains(&chunk_of(chunk)));
        self.chunks = kept;
        for chunk in gone {
            self.map.remove(chunk.addr().get(), CHUNK_SIZE);
            // SAFETY: `shared` took it with this layout, and all its blocks were free and are out of the list.
            unsafe { memory.give(chunk, chunk_layout()) };
        }
    }

    /// Gives all the memory back, when the core stops.
    ///
    /// # Panics
    ///
    /// When an arena is in use.
    pub(crate) fn clear(&mut self, memory: &Memory) {
        assert!(self.arenas.is_empty(), "a core stops with {} arenas in use", self.arenas.len());
        self.trim(memory);
    }
}

fn dedicated_layout(size: usize) -> Option<Layout> {
    Layout::from_size_align(size, OBJECT_ALIGN).ok()
}

/// Extends the range of addresses the write barrier compares with (FR-016) to `len` bytes from `start`.
fn widen_range(start: NonNull<u8>, len: usize) {
    let start = start.addr().get();
    core_ctx::with(|core| {
        let (low, span) = (core.arena_lo.get(), core.arena_span.get());
        let (new_low, end) =
            if span == 0 { (start, start + len) } else { (low.min(start), (low + span).max(start + len)) };
        core.arena_lo.set(new_low);
        core.arena_span.set(end - new_low);
    });
}
