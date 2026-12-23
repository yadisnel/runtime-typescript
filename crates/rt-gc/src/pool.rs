//! The arena memory of a core (FR-008): the chunks its shared blocks are cut from, the free blocks, the blocks of one
//! object and the arenas in use.

use std::alloc::Layout;
use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;

use crate::arena::{Arena, ArenaId, Block, Origin};
use crate::chunk_map::ChunkMap;
use crate::core_ctx;
use crate::memory::Memory;
use crate::object::OBJECT_ALIGN;
use crate::params::{CHUNK_SIZE, FIRST_ARENA_BLOCKS};
use crate::stats::Histogram;

/// The number of the size that the blocks of a large arena have.
pub(crate) const LAST_SIZE: usize = FIRST_ARENA_BLOCKS.len();

/// The arenas of a core and their memory.
#[derive(Debug)]
pub(crate) struct Pool {
    /// The sizes of a shared block, from the smallest.
    sizes: [usize; LAST_SIZE + 1],
    chunks: Vec<NonNull<u8>>,
    /// The addresses of `chunks`.
    map: ChunkMap,
    /// Shared blocks no arena uses, by the number of their size.
    free: [Vec<NonNull<u8>>; LAST_SIZE + 1],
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
    /// A pool whose blocks after the first ones of an arena have `block` bytes.
    pub(crate) fn new(block: usize) -> Self {
        let [first, second, third] = FIRST_ARENA_BLOCKS;
        Self {
            sizes: [first, second, third, block],
            chunks: Vec::new(),
            map: ChunkMap::default(),
            free: Default::default(),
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
            let size = match block.origin {
                Origin::Shared(number) => {
                    self.free[number].push(block.start);
                    continue;
                }
                Origin::Dedicated(size) => size,
            };
            self.dedicated.remove(&block.start.addr().get());
            let layout = dedicated_layout(size).expect("the layout it was taken with");
            // SAFETY: `dedicated` took it with this layout, and its arena is over.
            unsafe { memory.give(block.start, layout) };
        }
    }

    /// The number of the first size from the number `from` on where an object of `needed` bytes fits.
    pub(crate) fn size_for(&self, from: usize, needed: usize) -> usize {
        (from..LAST_SIZE).find(|number| self.sizes[*number] >= needed).unwrap_or(LAST_SIZE)
    }

    /// A shared block of the size `number`, not cleared, with the number of its size. When the core has no memory for more
    /// of them, it is a free one of another size where an object of `needed` bytes fits, the largest first.
    pub(crate) fn shared(&mut self, number: usize, needed: usize, memory: &Memory) -> Option<(NonNull<u8>, usize)> {
        if self.free[number].is_empty()
            && let Some(chunk) = memory.take(chunk_layout())
        {
            self.map.insert(chunk.addr().get(), 0);
            self.chunks.push(chunk);
            widen_range(chunk, CHUNK_SIZE);
            let size = self.sizes[number];
            // SAFETY: each block is inside the chunk.
            self.free[number].extend((0..CHUNK_SIZE / size).rev().map(|i| unsafe { chunk.add(i * size) }));
        }
        let others = (0..=LAST_SIZE).rev().filter(|other| self.sizes[*other] >= needed);
        let found = std::iter::once(number).chain(others).find(|size| !self.free[*size].is_empty())?;
        Some((self.free[found].pop()?, found))
    }

    /// The bytes of a shared block of the size `number`.
    pub(crate) fn size(&self, number: usize) -> usize {
        self.sizes[number]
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
        // The bytes of the free blocks of each chunk.
        let mut free_bytes = BTreeMap::<usize, usize>::new();
        for (blocks, size) in self.free.iter().zip(self.sizes) {
            for block in blocks {
                *free_bytes.entry(chunk_of(block)).or_default() += size;
            }
        }
        let is_whole = |(_, bytes): &(usize, usize)| *bytes == CHUNK_SIZE;
        let unused: BTreeSet<usize> = free_bytes.into_iter().filter(is_whole).map(|(chunk, _)| chunk).collect();
        for blocks in &mut self.free {
            blocks.retain(|block| !unused.contains(&chunk_of(block)));
        }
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
