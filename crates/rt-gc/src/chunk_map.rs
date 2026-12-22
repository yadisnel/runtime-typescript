//! The 1 MiB chunks a core owns, by address: from any address to the number the owner gave its chunk, in a hash table
//! with linear probing. The conservative scan asks it about every word of a stack.

use crate::params::CHUNK_SIZE;

/// Chunk number and value; the chunk 0 is the null page, which nobody owns.
type Entry = (usize, u32);
const EMPTY: Entry = (0, 0);

/// A map from chunks to numbers.
#[derive(Debug, Default)]
pub struct ChunkMap {
    /// A power of two of entries, at most half of them in use; empty before the first insertion.
    entries: Vec<Entry>,
    used: usize,
}

const fn chunk(address: usize) -> usize {
    address / CHUNK_SIZE
}

impl ChunkMap {
    fn slot(&self, chunk: usize) -> usize {
        // Fibonacci hashing: the high bits of the product, moved down.
        let hash = chunk.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        hash & (self.entries.len() - 1)
    }

    /// The number of the chunk that holds `address`, when the core owns it.
    #[must_use]
    pub fn get(&self, address: usize) -> Option<u32> {
        let wanted = chunk(address);
        if self.entries.is_empty() || wanted == 0 {
            return None;
        }
        let mut at = self.slot(wanted);
        loop {
            let (key, value) = self.entries[at];
            if key == wanted {
                return Some(value);
            }
            if key == 0 {
                return None;
            }
            at = (at + 1) & (self.entries.len() - 1);
        }
    }

    /// Gives `value` to the chunk at `address`, which has none.
    pub fn insert(&mut self, address: usize, value: u32) {
        if (self.used + 1) * 2 > self.entries.len() {
            let larger = vec![EMPTY; (self.entries.len() * 2).max(16)];
            self.refill(larger, |_| true);
        }
        self.put((chunk(address), value));
    }

    /// Forgets every chunk of the `len` bytes from `address`.
    pub fn remove(&mut self, address: usize, len: usize) {
        let gone = chunk(address)..chunk(address + len - 1) + 1;
        let same = vec![EMPTY; self.entries.len()];
        self.refill(same, |chunk| !gone.contains(&chunk));
    }

    fn refill(&mut self, fresh: Vec<Entry>, keep: impl Fn(usize) -> bool) {
        let old = std::mem::replace(&mut self.entries, fresh);
        self.used = 0;
        for entry in old.into_iter().filter(|(key, _)| *key != 0 && keep(*key)) {
            self.put(entry);
        }
    }

    fn put(&mut self, entry: Entry) {
        let mut at = self.slot(entry.0);
        while self.entries[at].0 != 0 {
            at = (at + 1) & (self.entries.len() - 1);
        }
        self.entries[at] = entry;
        self.used += 1;
    }
}
