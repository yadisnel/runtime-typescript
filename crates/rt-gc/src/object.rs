//! What the collector and the runtime must agree on about objects beyond the header (010, `contracts/layouts.md`): the
//! two addresses that are no object, the ids of the built-in kinds and the preamble of an array's element buffer.

use std::ptr::NonNull;

use crate::header::Header;

/// The address that stands for `null`.
pub const NULL: usize = 0;
/// The address that stands for `undefined`.
pub const UNDEFINED: usize = 8;
/// Every object starts at a multiple of this.
pub const OBJECT_ALIGN: usize = 16;

/// The type ids of the built-in kinds. A program's own types start at [`kind::FIRST_PROGRAM`].
pub mod kind {
    /// A free cell of the heap: no object has this id.
    pub const FREE: u32 = 0;
    /// Bytes without pointers; as an element type, elements without pointers.
    pub const RAW: u32 = 1;
    /// A string (004).
    pub const STRING: u32 = 2;
    /// An array that the runtime makes (FR-005): one of strings, or an append buffer. Every other type of array has an id
    /// of the program.
    pub const ARRAY: u32 = 3;
    /// The element buffer of an array.
    pub const ELEMENTS: u32 = 4;
    /// The limbs of a `bigint` (FR-012).
    pub const BIGINT: u32 = 5;
    /// A continuation waiting on a promise (FR-009).
    pub const CONTINUATION: u32 = 6;
    /// Element type: one pointer or `bigint`.
    pub const POINTER: u32 = 7;
    /// Element type: a closure.
    pub const CLOSURE: u32 = 8;
    /// Element type: a general union of 16 bytes.
    pub const UNION_16: u32 = 9;
    /// Element type: a general union of 24 bytes.
    pub const UNION_24: u32 = 10;
    /// An object whose keys only the running program knows: one that `JSON.parse` makes.
    pub const DYNAMIC: u32 = 11;
    /// A symbol, with its description (019 FR-001).
    pub const SYMBOL: u32 = 12;
    /// A weak cell, [`WeakCell`](crate::weak::WeakCell).
    pub const WEAK_CELL: u32 = 13;
    /// An array of strings, or of pairs of places, with a pointer behind to the object that has its other properties: what
    /// `RegExp.prototype.exec` gives (019 FR-011).
    pub const MATCH: u32 = 14;
    /// `Error`; its built-in subclasses follow in the order of `rt_abi::error::ErrorClass`.
    pub const ERROR: u32 = 16;
    /// The first id of a program's types.
    pub const FIRST_PROGRAM: u32 = 256;
}

/// Whether the value of a pointer field is the address of an object: not `null`, not `undefined` and not an inline
/// `bigint`, whose low bit is set.
#[must_use]
pub const fn is_object(address: usize) -> bool {
    address > UNDEFINED && address.is_multiple_of(8)
}

/// Reads the header of an object.
///
/// # Safety
///
/// `object` is the start of a live object, readable for 8 bytes.
#[must_use]
pub unsafe fn header(object: NonNull<u8>) -> Header {
    // SAFETY: the caller passes a live object, which starts with its header at a multiple of 8.
    unsafe { object.cast::<Header>().read() }
}

/// Writes the header of an object.
///
/// # Safety
///
/// `object` is the start of a live object outside read-only memory.
pub unsafe fn set_header(object: NonNull<u8>, header: Header) {
    // SAFETY: the caller passes a live, writable object, which starts with its header at a multiple of 8.
    unsafe { object.cast::<Header>().write(header) }
}

/// The start of an array's element buffer. The elements follow it, and the array points to the first of them.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(16))]
pub struct Elements {
    /// The header, of kind [`kind::ELEMENTS`].
    pub header: Header,
    /// The type id that says where an element holds pointers.
    pub elem_type: u32,
    /// The size of an element in bytes.
    pub elem_size: u32,
}
