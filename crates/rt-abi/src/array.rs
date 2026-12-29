//! Arrays (FR-005): a header object with the length, the capacity and a pointer to the first element, and a separate
//! buffer that holds the elements unboxed. `alloc.rs` allocates both.

use std::ptr::NonNull;

use rt_gc::header::Header;
pub use rt_gc::object::Elements;

/// The bytes of the buffer before its first element.
pub const ELEMENTS_OFFSET: usize = size_of::<Elements>();
/// The smallest capacity a growing array gets.
const MIN_CAPACITY: i64 = 4;

/// The header object of an array.
#[derive(Debug)]
#[repr(C)]
pub struct Array {
    /// The header.
    pub header: Header,
    /// The elements in use: the value of `length`.
    pub length: i64,
    /// The elements the buffer has room for.
    pub capacity: i64,
    /// The first element, or null while the capacity is 0.
    pub elements: *mut u8,
}

/// The object of a match of a pattern: an array, and the object with its other properties.
#[derive(Debug)]
#[repr(C)]
pub struct MatchArray {
    /// The match and its groups.
    pub array: Array,
    /// The object with `index`, `input`, `groups` and `indices`.
    pub record: *mut u8,
}

impl Array {
    /// The start of the buffer, or `None` while the capacity is 0.
    #[must_use]
    pub fn buffer(&self) -> Option<NonNull<Elements>> {
        // SAFETY: a non-null `elements` points past the start of the buffer it belongs to.
        NonNull::new(self.elements).map(|first| unsafe { first.sub(ELEMENTS_OFFSET) }.cast())
    }
}

/// The capacity of an array of `capacity` that must hold `needed`: double, or `needed` when double is not enough.
#[must_use]
pub fn grown_capacity(capacity: i64, needed: i64) -> i64 {
    capacity.saturating_mul(2).max(needed).max(MIN_CAPACITY)
}

/// The bytes of a buffer for `capacity` elements of `elem_size` bytes, or `None` when no memory could hold it or the
/// capacity is negative.
#[must_use]
pub fn buffer_size(capacity: i64, elem_size: u32) -> Option<usize> {
    let bytes = usize::try_from(capacity).ok()?.checked_mul(elem_size as usize)?.checked_add(ELEMENTS_OFFSET)?;
    (bytes <= isize::MAX.unsigned_abs() / 2).then_some(bytes)
}
