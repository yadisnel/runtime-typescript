//! The layouts of `contracts/layouts.md`: the size and alignment of each kind of value and the rule that places the
//! fields of an object (FR-002 to FR-004, FR-007, FR-008). The compiler applies the same rule in
//! `rtc-analysis/src/shapes.rs`; the types here are what the runtime reads and writes.

use std::mem::MaybeUninit;

pub use rt_gc::object::{NULL, UNDEFINED, is_object};

/// The largest union member stored in the payload; a larger one is stored as a pointer to a box.
pub const UNION_INLINE_MAX: u32 = 16;
/// The first byte of an object after its header.
const HEADER_SIZE: u32 = 8;
const POINTER_SIZE: u32 = 8;

/// The size and alignment of a value, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// The bytes it takes, a multiple of the alignment.
    pub size: u32,
    /// The alignment, a power of two.
    pub align: u32,
}

impl Layout {
    /// `boolean` and `u8`.
    pub const BYTE: Self = Self::scalar(1);
    /// `i32`, `u32` and `f32`.
    pub const WORD: Self = Self::scalar(4);
    /// `i64`, `u64`, `f64`, `number`, every pointer type and `bigint`.
    pub const DOUBLE: Self = Self::scalar(8);
    /// A closure: its code and its environment.
    pub const CLOSURE: Self = Self { size: 16, align: 8 };
    /// `decimal`.
    pub const DECIMAL: Self = Self::scalar(16);

    const fn scalar(size: u32) -> Self {
        Self { size, align: size }
    }

    /// `T | null`, `T | undefined` or `T | null | undefined` of a `T` that is not a pointer type: a tag and the value.
    #[must_use]
    pub const fn optional(self) -> Self {
        Self { size: self.size + self.align, align: self.align }
    }

    /// A general union of `members`: a tag and, from byte 8, a payload as large as the largest member, where a member
    /// over [`UNION_INLINE_MAX`] bytes counts as a pointer.
    #[must_use]
    pub fn union(members: &[Self]) -> Self {
        let payload = members.iter().map(|m| if m.is_boxed_in_union() { POINTER_SIZE } else { m.size }).max();
        Self { size: 8 + payload.unwrap_or(0).next_multiple_of(8), align: 8 }
    }

    /// Whether a general union stores a value of this layout as a pointer to a box.
    #[must_use]
    pub const fn is_boxed_in_union(self) -> bool {
        self.size > UNION_INLINE_MAX
    }
}

/// A field of an object type, in declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The layout of its value.
    pub layout: Layout,
    /// Whether the object says with a bit that the field is present: an optional field, unless its type is a pointer
    /// type without `undefined`, which is absent when it holds `undefined`.
    pub presence_bit: bool,
}

impl Field {
    /// A field that is always present, or whose absence is `undefined`.
    #[must_use]
    pub const fn new(layout: Layout) -> Self {
        Self { layout, presence_bit: false }
    }

    /// An optional field with a presence bit.
    #[must_use]
    pub const fn with_presence_bit(layout: Layout) -> Self {
        Self { layout, presence_bit: true }
    }
}

/// Where a field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// The offset of the value from the start of the object.
    pub offset: u32,
    /// The byte and the bit of its presence, when it has one.
    pub presence: Option<(u32, u8)>,
}

/// The layout of an object or class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectLayout {
    /// Every field: those of the superclass first, then the own ones, in declaration order.
    pub fields: Vec<Placed>,
    /// The end of the last field, where the fields of a subclass go on.
    end: u32,
    align: u32,
}

impl ObjectLayout {
    /// An object without fields: its header and, with `vtable`, the vtable pointer. Every class of an inheritance tree
    /// has the pointer when any class of the tree has an overridden method, so that a field keeps its offset in the
    /// subclasses.
    #[must_use]
    pub const fn new(vtable: bool) -> Self {
        let end = if vtable { HEADER_SIZE + POINTER_SIZE } else { HEADER_SIZE };
        Self { fields: Vec::new(), end, align: 8 }
    }

    /// The layout with the fields of one more class of the chain, or of the object type: first the presence bits of
    /// these fields, from bit 0 of the first byte up, then the fields.
    #[must_use]
    pub fn with_fields(&self, fields: &[Field]) -> Self {
        let mut out = self.clone();
        let bits_at = self.end;
        let mut bits = 0_u32;
        let presence = fields.iter().map(|field| {
            field.presence_bit.then(|| {
                bits += 1;
                (bits_at + (bits - 1) / 8, 1_u8 << ((bits - 1) % 8))
            })
        });
        let presence: Vec<Option<(u32, u8)>> = presence.collect();
        out.end += bits.div_ceil(8);
        for (field, presence) in fields.iter().zip(presence) {
            let offset = out.end.next_multiple_of(field.layout.align);
            out.fields.push(Placed { offset, presence });
            out.end = offset + field.layout.size;
            out.align = out.align.max(field.layout.align);
        }
        out
    }

    /// The size and alignment of the object.
    #[must_use]
    pub const fn layout(&self) -> Layout {
        Layout { size: self.end.next_multiple_of(self.align), align: self.align }
    }
}

/// A value of `T | null | undefined`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nullable<T> {
    /// A value.
    Value(T),
    /// `null`.
    Null,
    /// `undefined`.
    Undefined,
}

const TAG_VALUE: u8 = 0;
const TAG_NULL: u8 = 1;
const TAG_UNDEFINED: u8 = 2;

/// `T | null | undefined` of a `T` that is not a pointer type, as [`Layout::optional`] lays it out.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Optional<T: Copy> {
    tag: u8,
    value: MaybeUninit<T>,
}

impl<T: Copy> Optional<T> {
    /// The value.
    #[must_use]
    pub fn get(&self) -> Nullable<T> {
        match self.tag {
            // SAFETY: the tag 0 is written only with a value beside it.
            TAG_VALUE => Nullable::Value(unsafe { self.value.assume_init() }),
            TAG_NULL => Nullable::Null,
            _ => Nullable::Undefined,
        }
    }
}

impl<T: Copy> From<Nullable<T>> for Optional<T> {
    fn from(value: Nullable<T>) -> Self {
        match value {
            Nullable::Value(value) => Self { tag: TAG_VALUE, value: MaybeUninit::new(value) },
            Nullable::Null => Self { tag: TAG_NULL, value: MaybeUninit::uninit() },
            Nullable::Undefined => Self { tag: TAG_UNDEFINED, value: MaybeUninit::uninit() },
        }
    }
}

/// The value of a pointer type: null, `undefined` or the address of an object.
#[must_use]
pub fn nullable_pointer(pointer: *mut u8) -> Nullable<*mut u8> {
    match pointer.addr() {
        NULL => Nullable::Null,
        UNDEFINED => Nullable::Undefined,
        _ => Nullable::Value(pointer),
    }
}

/// The pointer that stands for `undefined`.
#[must_use]
pub const fn undefined() -> *mut u8 {
    std::ptr::without_provenance_mut(UNDEFINED)
}

/// A general union with a payload of `WORDS` 8-byte words (1 or 2).
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Union<const WORDS: usize> {
    tag: u8,
    payload: MaybeUninit<[u64; WORDS]>,
}

impl<const WORDS: usize> Union<WORDS> {
    /// The member numbered `tag` with `value`, which fits in the payload.
    #[must_use]
    pub fn new<T: Copy>(tag: u8, value: T) -> Self {
        const { assert!(size_of::<T>() <= 8 * WORDS) };
        let mut payload = MaybeUninit::<[u64; WORDS]>::zeroed();
        // SAFETY: `T` fits in the payload; a `decimal` is only 8-aligned there, hence the unaligned write.
        unsafe { payload.as_mut_ptr().cast::<T>().write_unaligned(value) };
        Self { tag, payload }
    }

    /// The number of the member it holds, in the order of the union's type.
    #[must_use]
    pub const fn tag(&self) -> u8 {
        self.tag
    }

    /// The payload read as a `T`.
    ///
    /// # Safety
    ///
    /// The union holds a member of type `T`.
    #[must_use]
    pub unsafe fn payload<T: Copy>(&self) -> T {
        const { assert!(size_of::<T>() <= 8 * WORDS) };
        // SAFETY: the caller knows a `T` was written; it is only 8-aligned, hence the unaligned read.
        unsafe { self.payload.as_ptr().cast::<T>().read_unaligned() }
    }
}

/// A closure value (FR-007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct Closure {
    /// The function, which takes the environment as its first argument.
    pub code: *const (),
    /// The object with the captured values, or null when it captures nothing.
    pub env: *mut u8,
}

/// The start of a vtable in read-only memory (FR-008); the code pointers of its slots follow, in declaration order.
#[derive(Debug)]
#[repr(C)]
pub struct Vtable {
    /// The type id of the class.
    pub class_id: u32,
    /// The vtable of the superclass, or null.
    pub superclass: *const Self,
}

impl Vtable {
    /// The code pointer of slot `index`.
    ///
    /// # Safety
    ///
    /// `vtable` is a whole vtable with more than `index` slots.
    #[must_use]
    pub unsafe fn slot(vtable: *const Self, index: usize) -> *const () {
        // SAFETY: the slots are pointers right after the 16 bytes of the start, and the caller gives one of them.
        unsafe { vtable.add(1).cast::<*const ()>().add(index).read() }
    }

    /// Whether `vtable` is of the class `class_id` or of a subclass of it.
    ///
    /// # Safety
    ///
    /// `vtable` is null or a vtable whose chain of superclasses ends in null.
    #[must_use]
    pub unsafe fn inherits(mut vtable: *const Self, class_id: u32) -> bool {
        // SAFETY: the caller gives null or a vtable, and each one links to another or to null.
        while let Some(class) = unsafe { vtable.as_ref() } {
            if class.class_id == class_id {
                return true;
            }
            vtable = class.superclass;
        }
        false
    }
}
