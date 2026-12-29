//! What the collector publishes for the metrics of 053 (FR-013).

use std::time::Duration;

/// How many buckets a histogram has.
const BUCKETS: usize = 40;

/// A histogram with one bucket per power of two: bucket 0 counts the zeros, and bucket `i` the values from `2^(i−1)`
/// to `2^i − 1`; the last one also counts everything above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Histogram {
    /// The count of each bucket.
    pub buckets: [u64; BUCKETS],
    /// The sum of the values.
    pub sum: u64,
    /// The largest value.
    pub max: u64,
}

impl Default for Histogram {
    fn default() -> Self {
        Self { buckets: [0; BUCKETS], sum: 0, max: 0 }
    }
}

impl Histogram {
    /// Counts a value.
    pub fn add(&mut self, value: u64) {
        let bucket = (u64::BITS - value.leading_zeros()) as usize;
        self.buckets[bucket.min(BUCKETS - 1)] += 1;
        self.sum = self.sum.saturating_add(value);
        self.max = self.max.max(value);
    }

    /// Counts a time, in microseconds.
    pub(crate) fn add_time(&mut self, time: Duration) {
        self.add(u64::try_from(time.as_micros()).unwrap_or(u64::MAX));
    }

    /// How many values it counted.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.buckets.iter().sum()
    }
}

/// The figures of a core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HeapStats {
    /// The bytes of the objects in the heap, the dead ones not swept yet included.
    pub heap_bytes: usize,
    /// The bytes that the core has taken from its heap for objects since it started.
    pub allocated_bytes: u64,
    /// The bytes of the objects the last collection left alive.
    pub live_bytes: usize,
    /// The memory the heap and the arenas took from the core.
    pub reserved_bytes: usize,
    /// How many minor collections ended.
    pub minor_collections: u64,
    /// How many major collections ended.
    pub major_collections: u64,
    /// The pauses of the minor collections, in microseconds.
    pub minor_pauses: Histogram,
    /// Those of the major ones: one per slice of an incremental mark and one per collection.
    pub major_pauses: Histogram,
    /// The objects the last collection reached first by a word that may not be a pointer.
    pub conservative_objects: u64,
    /// The bytes each finished arena held.
    pub arena_bytes: Histogram,
    /// The bytes that each finished request had in its arena and in those started inside it.
    pub request_arena_bytes: Histogram,
    /// The objects that each finished request allocated in the heap.
    pub request_objects: Histogram,
    /// The arenas in use.
    pub arenas: usize,
}
