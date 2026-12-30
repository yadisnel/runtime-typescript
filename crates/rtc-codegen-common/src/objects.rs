//! The places inside the objects that the generated code reads by itself (010 `contracts/layouts.md`), and what the members
//! of a union are told by.

use rtc_analysis::repr::Repr;
use rtc_ir::inst::Region;
use rtc_ir::{Module, Type};

use crate::layout::{self, PAYLOAD_OFFSET, Part, WORD};

/// The offset of the address of the vtable in an object.
pub const VTABLE: u32 = 8;
/// The offsets in a vtable of the one of the superclass and of the first function.
pub const SUPERCLASS: u32 = 8;
/// The offset of the first function of a vtable.
pub const FIRST_SLOT: u32 = 16;
/// The bytes of each function of a vtable.
pub const SLOT_SIZE: u32 = 8;

/// The offset of the length of an array.
pub const LENGTH: u32 = 8;
/// The offset of the elements that an array has room for.
pub const CAPACITY: u32 = 16;
/// The offset of the address of the elements of an array.
pub const ELEMENTS: u32 = 24;
/// The size of the object of an array, whose elements are apart.
pub const ARRAY_SIZE: u32 = 32;

/// The bits of `null` where it is a value of a pointer type.
pub const NULL: i64 = 0;
/// The bits of `undefined` there; every object has a greater address.
pub const UNDEFINED: i64 = 8;

/// The type id of a string.
pub const STRING: i64 = 2;
/// The type id of a symbol.
pub const SYMBOL: i64 = 12;

/// The name, after `rt.type.`, of the entry with the ids of every promise.
pub const ANY_PROMISE: &str = "promise";

/// What a function of the runtime takes for `region`.
#[must_use]
pub fn region_argument(region: Region) -> i64 {
    /// The region arguments of the runtime.
    const HEAP: i64 = 0;
    const ARENA: i64 = 1;
    if region == Region::Arena { ARENA } else { HEAP }
}

/// The place of the way `member` is held among those of a general union.
#[must_use]
pub fn position(module: &Module, reprs: &[Repr], member: &Type) -> Option<i64> {
    let held = layout::repr(module, member);
    (0..).zip(reprs).find(|(_, repr)| held.as_ref() == Some(repr)).map(|(at, _)| at)
}

/// The place of a scalar of a member among the scalars of a general union: the tag is the first one.
#[must_use]
pub fn word_of(part: Part) -> usize {
    ((PAYLOAD_OFFSET + part.offset) / WORD) as usize
}

/// How many classes a member of a union has above it, after `ptr` and `Iterable`, which are any object that the others are
/// not.
#[must_use]
pub fn depth(module: &Module, member: &Type) -> u32 {
    if *member == Type::Ptr {
        return 0;
    }
    if module.is_iterable(member) {
        return 1;
    }
    let mut depth = 2;
    let mut shape = if let Type::Struct(shape) = member { Some(*shape) } else { None };
    while let Some(id) = shape {
        depth += 1;
        shape = module.shapes[id as usize].extends;
    }
    depth
}
