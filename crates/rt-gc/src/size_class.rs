//! The size classes of small objects (FR-003): 16-byte steps up to 128 bytes, then eight steps per power of two, each
//! 12.5 % of the power below it, up to 8 KiB.

use crate::params::SMALL_MAX;

/// How many classes there are.
pub const COUNT: usize = 8 + 6 * 8;

const STEP: usize = 16;
const LINEAR_MAX: usize = 128;
const LINEAR_CLASSES: usize = LINEAR_MAX / STEP;
const LINEAR_MAX_LOG2: usize = 7;

/// The class of an object of `size` bytes, from 1 to [`SMALL_MAX`].
#[must_use]
pub const fn class_of(size: usize) -> usize {
    debug_assert!(size >= 1 && size <= SMALL_MAX);
    let last = size - 1;
    if size <= LINEAR_MAX {
        return last / STEP;
    }
    let power = last.ilog2() as usize;
    LINEAR_CLASSES + (power - LINEAR_MAX_LOG2) * 8 + ((last - (1 << power)) >> (power - 3))
}

/// The bytes of a cell of `class`.
#[must_use]
pub const fn class_size(class: usize) -> usize {
    if class < LINEAR_CLASSES {
        return (class + 1) * STEP;
    }
    let (power, step) = ((class - LINEAR_CLASSES) / 8 + LINEAR_MAX_LOG2, (class - LINEAR_CLASSES) % 8 + 1);
    (1 << power) + (step << (power - 3))
}
