//! The parameters of `contracts/gc-parameters.md` that a program can set.

use std::time::Duration;

/// The size and alignment of the memory the heap and the arenas ask for: 1 MiB.
pub const CHUNK_SIZE: usize = 1 << 20;
/// The largest small object.
pub const SMALL_MAX: usize = 8 << 10;
/// The largest object stored in a shared arena block.
pub const ARENA_SHARED_MAX: usize = 16 << 10;
/// The sizes of the first blocks of an arena, one of each. The ones after them have `GcParams::arena_block` bytes. Each
/// block starts with 16 bytes of its own, and the first one has room for 1 KiB of objects besides them.
pub const FIRST_ARENA_BLOCKS: [usize; 4] = [(1 << 10) + 16, 1 << 9, 2 << 10, 8 << 10];
/// The bytes of the heap one card covers.
pub const CARD_SIZE: usize = 64;

/// The parameters of a core's heap and arenas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GcParams {
    /// `gc.heap_growth` in hundredths: how much the heap grows between two major collections, in percent of its live
    /// bytes.
    pub heap_growth_percent: u32,
    /// `gc.min_threshold`: the bytes allocated before a collection starts, at least.
    pub min_threshold: usize,
    /// `gc.slice`: how long the collector works at a time while the core is idle.
    pub slice: Duration,
    /// `gc.arena_block`: the size of a shared arena block after the first ones, a power of two from 32 KiB to 1 MiB.
    pub arena_block: usize,
    /// Whether minor collections run between the major ones.
    pub generational: bool,
    /// `RT_GC_VERIFY=1`: every collection checks the heap.
    pub verify: bool,
    /// `RT_GC_STRESS=1`: every allocation collects.
    pub stress: bool,
}

impl Default for GcParams {
    fn default() -> Self {
        Self {
            heap_growth_percent: 100,
            min_threshold: 8 << 20,
            slice: Duration::from_millis(1),
            arena_block: 64 << 10,
            generational: true,
            verify: false,
            stress: false,
        }
    }
}

impl GcParams {
    /// The defaults with the variables `RT_GC_VERIFY` and `RT_GC_STRESS`, read through `variable`. A release build
    /// has no stress mode.
    #[must_use]
    pub fn from_env(variable: impl Fn(&str) -> Option<String>) -> Self {
        Self::default().with_env(variable)
    }

    /// These parameters with what the variables of [`GcParams::from_env`] ask for.
    #[must_use]
    pub fn with_env(self, variable: impl Fn(&str) -> Option<String>) -> Self {
        let on = |name| variable(name).as_deref() == Some("1");
        Self { verify: on("RT_GC_VERIFY"), stress: cfg!(debug_assertions) && on("RT_GC_STRESS"), ..self }
    }

    /// What is wrong with a parameter that has no meaning, if any has none.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        let block = self.arena_block;
        if !block.is_power_of_two() || !(2 * ARENA_SHARED_MAX..=CHUNK_SIZE).contains(&block) {
            return Some(format!("gc.arena_block must be a power of two from 32 KiB to 1 MiB, not {block}"));
        }
        (self.heap_growth_percent == 0).then(|| "gc.heap_growth must be 0.01 or more".to_owned())
    }

    /// Panics when a parameter has no meaning.
    pub(crate) fn check(&self) {
        if let Some(problem) = self.problem() {
            panic!("{problem}");
        }
    }

    /// The bytes allocated that start the next collection when the heap may grow `growth` bytes.
    pub(crate) fn threshold(&self, growth: usize) -> usize {
        if self.stress { 0 } else { growth.max(self.min_threshold) }
    }

    /// The bytes that the minor collections may keep between two major ones over the `live` bytes of the last. They are
    /// beside those that the program allocates before the next collection, and to mark a small heap whole takes about as
    /// long as a minor collection, so it has an eighth of them.
    pub(crate) fn old_growth(&self, live: usize) -> usize {
        self.growth_of(live).max(self.min_threshold / 8)
    }

    /// The bytes a heap of `live` bytes may grow between two major collections.
    pub(crate) fn growth_of(&self, live: usize) -> usize {
        (live / 100).saturating_mul(self.heap_growth_percent as usize)
    }
}
