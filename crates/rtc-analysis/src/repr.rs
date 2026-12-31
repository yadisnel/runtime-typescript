//! How a value of a type is held in a field, a variable or an element, with its size and its alignment: the rows of
//! `contracts/layouts.md`.

use rtc_types::intern::{Interner, Type, TypeId, made_by};
use rtc_types::lists::Lists;
use rtc_types::numeric::Native;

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
    /// A 16-bit integer.
    I16,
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
            Repr::I16 => (2, 2),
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

    /// Whether a value may be a function.
    #[must_use]
    pub fn has_closure(&self) -> bool {
        match self {
            Repr::Closure => true,
            Repr::Optional(value) => value.has_closure(),
            Repr::Union(members) => members.iter().any(Repr::has_closure),
            _ => false,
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
        Self::of_members(members, nullish)
    }

    /// The representation of a field of type `ty`, as the IR has it: a value of `object` may be a function, one of an
    /// object type may be a primitive with its members, and a class is the function that makes its objects.
    #[must_use]
    pub fn held(types: &mut Interner, ty: TypeId) -> Self {
        let ty = types.expand(ty);
        let mut nullish = false;
        let mut members = Vec::new();
        for member in types.members(ty) {
            match types.get(member) {
                Type::Null | Type::Undefined | Type::Void | Type::Never => nullish = true,
                _ => members.extend(Self::held_as(types, member)),
            }
        }
        Self::of_members(members, nullish)
    }

    /// The representations that a value of the member `ty` of a union may have.
    fn held_as(types: &mut Interner, ty: TypeId) -> Vec<Self> {
        let ty = types.expand(ty);
        match types.get(ty).clone() {
            Type::NonPrimitive => vec![Repr::Closure, Repr::Pointer],
            Type::Class(_) => vec![Repr::Closure],
            Type::Object { calls, .. } if !calls.is_empty() => vec![Repr::Closure],
            Type::Object { properties, .. } => match (properties.as_slice(), made_by(&properties)) {
                ([], _) => vec![Repr::Any],
                (_, Some(construct)) => vec![Self::held(types, construct)],
                _ => {
                    let primitives = Lists::default().primitives(types, ty);
                    let held = primitives.into_iter().map(|primitive| Self::of_member(types, primitive));
                    [Repr::Pointer].into_iter().chain(held).collect()
                }
            },
            Type::Intersection(parts) => {
                let parts =
                    parts.into_iter().filter(|part| *types.get(*part) != Type::NonPrimitive).collect::<Vec<_>>();
                let held = parts.into_iter().map(|part| Self::held(types, part));
                vec![held.fold(Repr::Pointer, |all, part| if part == Repr::Pointer { all } else { part })]
            }
            _ => vec![Self::of_member(types, ty)],
        }
    }

    /// The representation of a union of values held as `members`; `nullish` says whether `null` or `undefined` is one
    /// more member. The code generators call it with the unions of the IR, so that both agree on every field.
    #[must_use]
    pub fn of_members(mut members: Vec<Repr>, nullish: bool) -> Self {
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
            Type::Native(native) => match native {
                Native::U8 => Repr::U8,
                Native::I32 => Repr::I32,
                Native::U32 => Repr::U32,
                Native::I64 => Repr::I64,
                Native::U64 => Repr::U64,
                Native::F32 => Repr::F32,
            },
            Type::BigInt | Type::BigIntLiteral(_) => Repr::BigInt,
            Type::EnumMember { value, .. } => Self::of(types, *value),
            Type::Intersection(parts) => {
                let known = parts.iter().map(|part| Self::of(types, *part)).filter(|repr| *repr != Repr::Any);
                known.reduce(|a, b| if a == Repr::Pointer { b } else { a }).unwrap_or(Repr::Any)
            }
            Type::Object { properties, calls } if !calls.is_empty() && properties.is_empty() => Repr::Closure,
            Type::Error | Type::Unknown | Type::Param(_) | Type::Utility { .. } => Repr::Any,
            _ => Repr::Pointer,
        }
    }
}

/// Whether a value of type `ty` may be an object that can change: strings, numbers and functions cannot.
#[must_use]
pub fn is_mutable(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).iter().any(|m| match types.get(*m) {
        Type::Object { properties, calls } => calls.is_empty() || !properties.is_empty(),
        Type::Error
        | Type::Unknown
        | Type::NonPrimitive
        | Type::Param(_)
        | Type::Utility { .. }
        | Type::Array { .. }
        | Type::Tuple { .. }
        | Type::Instance { .. }
        | Type::Class(_) => true,
        Type::Intersection(parts) => parts.iter().all(|part| is_mutable(types, *part)),
        _ => false,
    })
}

/// Whether an object of type `ty` may hold another object that can change.
#[must_use]
pub fn holds_mutable(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).into_iter().any(|member| match types.get(member) {
        Type::Array { element, .. } => is_mutable(types, *element),
        Type::Tuple { elements, .. } => elements.iter().any(|e| is_mutable(types, *e)),
        Type::Object { properties, .. } => properties.iter().any(|p| is_mutable(types, p.ty)),
        _ => is_mutable(types, member),
    })
}

/// Whether a value of type `ty` may be a function.
#[must_use]
pub fn may_be_called(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).iter().any(|m| match types.get(*m) {
        Type::Object { calls, .. } => !calls.is_empty(),
        Type::Error
        | Type::Unknown
        | Type::NonPrimitive
        | Type::Param(_)
        | Type::Utility { .. }
        | Type::Instance { .. } => true,
        Type::Intersection(parts) => parts.iter().any(|part| may_be_called(types, *part)),
        _ => false,
    })
}

/// `value` rounded up to a multiple of `align`.
#[must_use]
pub(crate) fn align_up(value: u32, align: u32) -> u32 {
    value.div_ceil(align) * align
}
