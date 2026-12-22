//! How a value of a type is held in a field, a variable or an element, with its size and its alignment: the rows of
//! 010 `contracts/layouts.md`.

use rtc_types::intern::{Interner, Type, TypeId};

/// The bytes a member of a union may take before it is boxed.
const MAX_PAYLOAD: u32 = 16;
/// The bytes of a pointer, a tag's slot in a general union and the header of an object.
pub(crate) const WORD: u32 = 8;

/// The representation of a value.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Repr {
    /// `boolean`: one byte.
    Bool,
    /// `u8`.
    U8,
    /// `i32`.
    I32,
    /// `u32`.
    U32,
    /// `f32`.
    F32,
    /// `i64`.
    I64,
    /// `u64`.
    U64,
    /// `number`, `f64`.
    F64,
    /// The address of an object, a string or an array, with the addresses of `null` and `undefined`.
    Pointer,
    /// `bigint`: inline or the address of its limbs.
    BigInt,
    /// `decimal`.
    Decimal,
    /// A function value: its code and its environment.
    Closure,
    /// A value that is not a pointer, or `null`, or `undefined`: a tag and the value.
    Optional(Box<Repr>),
    /// Any other union: a tag, the index of the member, and the payload of the largest one.
    Union(Vec<Repr>),
    /// A value whose type says nothing of its representation (`unknown`): a tag and a payload of two words.
    Any,
}

impl Repr {
    /// The size and the alignment, in bytes.
    #[must_use]
    pub fn layout(&self) -> (u32, u32) {
        match self {
            Repr::Bool | Repr::U8 => (1, 1),
            Repr::I32 | Repr::U32 | Repr::F32 => (4, 4),
            Repr::I64 | Repr::U64 | Repr::F64 | Repr::Pointer | Repr::BigInt => (8, 8),
            Repr::Decimal => (16, 16),
            Repr::Closure => (16, 8),
            Repr::Optional(value) => {
                let (size, align) = value.layout();
                (size + align, align)
            }
            Repr::Union(members) => {
                let inline = |size| if size > MAX_PAYLOAD { WORD } else { size };
                let payload = members.iter().map(|m| inline(m.layout().0)).max().unwrap_or(0);
                (WORD + align_up(payload, WORD), WORD)
            }
            Repr::Any => (WORD + MAX_PAYLOAD, WORD),
        }
    }

    /// The representation of a value of type `ty`.
    #[must_use]
    pub fn of(types: &Interner, ty: TypeId) -> Self {
        let mut nullish = false;
        let mut members = Vec::new();
        for member in types.members(ty) {
            match types.get(member) {
                Type::Null | Type::Undefined | Type::Void | Type::Never => nullish = true,
                _ => members.push(Self::of_member(types, member)),
            }
        }
        members.sort();
        members.dedup();
        if members.contains(&Repr::Any) {
            return Repr::Any;
        }
        match (members.len(), nullish) {
            (0, _) => Repr::Pointer,
            (1, false) => members.remove(0),
            (1, true) if members[0] == Repr::Pointer => Repr::Pointer,
            (1, true) => Repr::Optional(Box::new(members.remove(0))),
            (_, true) if !members.contains(&Repr::Pointer) => {
                // `null` and `undefined` are the two addresses of a pointer that name no object.
                members.push(Repr::Pointer);
                members.sort();
                Repr::Union(members)
            }
            _ => Repr::Union(members),
        }
    }

    fn of_member(types: &Interner, member: TypeId) -> Self {
        match types.get(member) {
            Type::Boolean | Type::BooleanLiteral(_) => Repr::Bool,
            Type::Number | Type::NumberLiteral(_) => Repr::F64,
            Type::BigInt => Repr::BigInt,
            Type::EnumMember { value, .. } => Self::of(types, *value),
            Type::Object { properties, calls } if !calls.is_empty() && properties.is_empty() => Repr::Closure,
            Type::Error | Type::Unknown | Type::Param(_) | Type::Utility { .. } => Repr::Any,
            _ => Repr::Pointer,
        }
    }
}

/// `value` rounded up to a multiple of `align`.
#[must_use]
pub(crate) fn align_up(value: u32, align: u32) -> u32 {
    value.div_ceil(align) * align
}
