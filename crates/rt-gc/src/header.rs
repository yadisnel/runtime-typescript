//! The 8 bytes every collected object starts with (010 FR-001): a 32-bit type id, 8 flags, 8 bits of region and 16
//! bits of the collector, from the least significant bit up.

use std::fmt;
use std::ops::BitOr;

const FLAGS_SHIFT: u32 = 32;
const REGION_SHIFT: u32 = 40;
const COLLECTOR_SHIFT: u32 = 48;

/// Where an object lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Region {
    /// The core's heap, managed by the collector.
    Heap = 0,
    /// An arena of a request or task.
    Arena = 1,
    /// The executable's read-only segments: literals, `comptime` constants and assets.
    ReadOnly = 2,
    /// The frame of a function.
    Stack = 3,
}

/// The collector's flags of a header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags(u8);

impl Flags {
    /// Reached by the running or the last collection.
    pub const MARK: Self = Self(1);
    /// Of the old generation: it survived a collection.
    pub const OLD: Self = Self(2);
    /// Must stay at its address. The collector moves nothing, so today it says what is always true.
    pub const PINNED: Self = Self(4);
    /// Never collected.
    pub const IMMORTAL: Self = Self(8);
    /// Given to `Object.freeze`. The collector keeps it.
    pub const FROZEN: Self = Self(16);
    /// Has a secret: the memory is overwritten when it is freed.
    pub const SECRET: Self = Self(32);
    /// An array that no write may change: a copy that the program takes for the original. The collector keeps it.
    pub const LOCKED: Self = Self(64);

    /// The flags as the byte of the header.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }
}

impl BitOr for Flags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// An object header.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Header(u64);

impl Header {
    /// The header of a new object of `type_id` in `region`.
    #[must_use]
    pub const fn new(type_id: u32, region: Region) -> Self {
        // `From` is not const; both conversions only widen.
        Self(type_id as u64 | (region as u64) << REGION_SHIFT)
    }

    /// The header of a constant of `type_id` in read-only memory.
    #[must_use]
    pub const fn immortal(type_id: u32) -> Self {
        Self::new(type_id, Region::ReadOnly).with(Flags::IMMORTAL)
    }

    /// The header of an object of `type_id` in the frame of a function: no collector manages it, and its fields and its
    /// flags are written as those of any other.
    #[must_use]
    pub const fn in_frame(type_id: u32) -> Self {
        Self::new(type_id, Region::Stack).with(Flags::IMMORTAL)
    }

    /// The header as its 64 bits.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.0
    }

    /// The type id: a shape, a class or a built-in kind.
    #[must_use]
    pub const fn type_id(self) -> u32 {
        (self.0 & 0xFFFF_FFFF) as u32
    }

    /// Where the object lives.
    #[must_use]
    pub const fn region(self) -> Region {
        match (self.0 >> REGION_SHIFT) & 0xFF {
            0 => Region::Heap,
            1 => Region::Arena,
            3 => Region::Stack,
            _ => Region::ReadOnly,
        }
    }

    /// Whether any flag of `flags` is set.
    #[must_use]
    pub const fn has(self, flags: Flags) -> bool {
        self.0 & ((flags.0 as u64) << FLAGS_SHIFT) != 0
    }

    /// The header with `flags` set.
    #[must_use]
    pub const fn with(self, flags: Flags) -> Self {
        Self(self.0 | (flags.0 as u64) << FLAGS_SHIFT)
    }

    /// The header with `flags` cleared.
    #[must_use]
    pub const fn without(self, flags: Flags) -> Self {
        Self(self.0 & !((flags.0 as u64) << FLAGS_SHIFT))
    }

    /// The 16 bits reserved for the collector.
    #[must_use]
    pub const fn collector_bits(self) -> u16 {
        (self.0 >> COLLECTOR_SHIFT) as u16
    }

    /// The header with the collector's 16 bits replaced.
    #[must_use]
    pub const fn with_collector_bits(self, bits: u16) -> Self {
        Self(self.0 & ((1 << COLLECTOR_SHIFT) - 1) | (bits as u64) << COLLECTOR_SHIFT)
    }
}

impl fmt::Debug for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flags = (self.0 >> FLAGS_SHIFT) & 0xFF;
        let (id, region, collector) = (self.type_id(), self.region(), self.collector_bits());
        write!(f, "Header(type {id}, {region:?}, flags {flags:#x}, collector {collector:#x})")
    }
}
