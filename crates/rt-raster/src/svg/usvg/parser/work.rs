//! How much a drawing may ask for while it is read.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::svg::roxmltree::Error;

/// The work that is left for reading a drawing and those that it has inside.
///
/// What an element refers to is converted in each place that refers to it, and a compressed file is much smaller than
/// its text: without an end, a drawing of some kilobytes asks for any time and any memory.
#[derive(Clone, Debug)]
pub struct Work {
    left: Arc<AtomicU64>,
    /// How many drawings are around this one.
    level: u32,
}

impl Work {
    /// An element without attributes costs one each time that it is converted, so there are at most this many.
    const MOST: u64 = 1_000_000;
    /// How many bytes cost as much as an element.
    const BYTES: usize = 16;
    /// How many drawings may be one inside another. Each one takes its own place in the stack.
    const LEVELS: u32 = 4;

    /// The work of a drawing that is in no other.
    pub fn new() -> Self {
        Self { left: Arc::new(AtomicU64::new(Self::MOST)), level: 0 }
    }

    /// The same work for a drawing inside this one, or nothing when there are too many around it.
    pub(crate) fn inside(&self) -> Option<Self> {
        let level = self.level + 1;
        (level <= Self::LEVELS).then(|| Self { left: Arc::clone(&self.left), level })
    }

    /// What `length` bytes cost.
    pub(crate) fn of_bytes(length: usize) -> u64 {
        (length / Self::BYTES) as u64
    }

    /// How many bytes may still be read.
    pub(crate) fn bytes_left(&self) -> u64 {
        self.left.load(Ordering::Relaxed).saturating_mul(Self::BYTES as u64)
    }

    /// Counts `amount`. Once there is no more, nothing else of the drawing is read.
    pub(crate) fn spend(&self, amount: u64) -> Result<(), Error> {
        let left = self.left.load(Ordering::Relaxed).checked_sub(amount);
        self.left.store(left.unwrap_or(0), Ordering::Relaxed);
        left.map(drop).ok_or(Error::NodesLimitReached)
    }

    /// Leaves no work, after something that asked for more than there was.
    pub(crate) fn end(&self) {
        self.left.store(0, Ordering::Relaxed);
    }

    pub(crate) fn is_spent(&self) -> bool {
        self.left.load(Ordering::Relaxed) == 0
    }
}

impl Default for Work {
    fn default() -> Self {
        Self::new()
    }
}
