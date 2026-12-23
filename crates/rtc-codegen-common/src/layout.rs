//! How the values and the objects of the IR are held (010 `contracts/layouts.md`): the scalars of each value, which are
//! also its registers, and the places of the fields of a shape.

use rt_abi::object::kind;
use rt_abi::{AMBIGUOUS, HELD_OPTIONAL, HELD_UNION};
use rtc_analysis::layout::{Absence, FieldSpec, Layout};
use rtc_analysis::repr::Repr;
use rtc_ir::{Module, Type};

/// The offset of the payload of a general union.
pub const PAYLOAD_OFFSET: u32 = 8;
/// The bytes of a word of the payload.
pub const WORD: u32 = 8;
/// The type id of the arrays of strings, which the runtime makes too.
pub const ARRAY_OF_STRINGS: u32 = kind::ARRAY;
/// The bytes of an array, and where it points to its elements, which start inside their buffer.
const ARRAY_SIZE: u32 = 32;
const ARRAY_ELEMENTS: u32 = 24;
/// The offset of the state of a promise.
pub const PROMISE_STATE: u32 = 8;
/// The offset of its reason.
pub const PROMISE_REASON: u32 = 24;
/// The offset of its value, which ends it.
pub const PROMISE_VALUE: u32 = 32;
/// The offsets of its continuations and of its reason.
const PROMISE_POINTERS: [u32; 2] = [16, PROMISE_REASON];

/// A machine scalar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scalar {
    /// One byte.
    I8,
    /// Two bytes.
    I16,
    /// Four bytes.
    I32,
    /// Eight bytes, addresses included.
    I64,
    /// An `f32`.
    F32,
    /// An `f64`.
    F64,
}

/// What the collector finds in a scalar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pointer {
    /// Never a pointer.
    No,
    /// The value of a pointer type or a `bigint`.
    Exact,
    /// A word of the payload of a union, which may be a pointer.
    Ambiguous,
}

/// A scalar of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Part {
    /// Its offset from the start of the value.
    pub offset: u32,
    /// What it is.
    pub scalar: Scalar,
    /// What the collector finds in it.
    pub pointer: Pointer,
}

/// How a value is held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueLayout {
    /// Its representation; none for `void`.
    pub repr: Option<Repr>,
    /// Its bytes in memory.
    pub size: u32,
    /// Its alignment.
    pub align: u32,
    /// Its scalars, in the order of their offsets.
    pub parts: Vec<Part>,
}

/// The representation of a value of type `ty`; none for `void`.
#[must_use]
pub fn repr(module: &Module, ty: &Type) -> Option<Repr> {
    Some(match ty {
        Type::I1 => Repr::Bool,
        Type::I8 => Repr::U8,
        Type::I16 => Repr::I16,
        Type::I32 => Repr::I32,
        Type::U32 => Repr::U32,
        Type::I64 | Type::RawPtr => Repr::I64,
        Type::U64 => Repr::U64,
        Type::F32 => Repr::F32,
        Type::F64 => Repr::F64,
        Type::BigInt => Repr::BigInt,
        Type::Decimal => Repr::Decimal,
        Type::Closure(_) => Repr::Closure,
        Type::Void => return None,
        Type::Union(id) => {
            let members = &module.unions[*id as usize];
            let (units, values): (Vec<&Type>, Vec<&Type>) = members.iter().partition(|m| is_unit(m));
            Repr::of_members(values.iter().filter_map(|m| repr(module, m)).collect(), !units.is_empty())
        }
        Type::Null
        | Type::Undefined
        | Type::Ptr
        | Type::Str
        | Type::Symbol
        | Type::Struct(_)
        | Type::Array(_)
        | Type::Promise(_) => Repr::Pointer,
    })
}

/// Whether the type has a single value.
#[must_use]
pub fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Null | Type::Undefined)
}

/// The tag of an optional value that is a `member`: 0 when it holds a value.
#[must_use]
pub const fn optional_tag(member: &Type) -> u8 {
    match member {
        Type::Null => 1,
        Type::Undefined => 2,
        _ => 0,
    }
}

/// The scalars of a value held as `repr`.
#[must_use]
pub fn parts(repr: &Repr) -> Vec<Part> {
    let part = |offset, scalar, pointer| Part { offset, scalar, pointer };
    let one = |scalar| vec![part(0, scalar, Pointer::No)];
    match repr {
        Repr::Bool | Repr::U8 => one(Scalar::I8),
        Repr::I16 => one(Scalar::I16),
        Repr::I32 | Repr::U32 => one(Scalar::I32),
        Repr::F32 => one(Scalar::F32),
        Repr::I64 | Repr::U64 => one(Scalar::I64),
        Repr::F64 => one(Scalar::F64),
        Repr::Pointer | Repr::BigInt => vec![part(0, Scalar::I64, Pointer::Exact)],
        Repr::Decimal => vec![part(0, Scalar::I64, Pointer::No), part(WORD, Scalar::I64, Pointer::No)],
        Repr::Closure => vec![part(0, Scalar::I64, Pointer::No), part(WORD, Scalar::I64, Pointer::Exact)],
        Repr::Optional(value) => {
            let (_, align) = value.layout();
            let value = parts(value).into_iter().map(|p| Part { offset: p.offset + align, ..p });
            one(Scalar::I8).into_iter().chain(value).collect()
        }
        Repr::Union(_) | Repr::Any => {
            let (size, _) = repr.layout();
            let words = (PAYLOAD_OFFSET..size).step_by(WORD as usize);
            let words = words.map(|at| part(at, Scalar::I64, word_pointer(repr, at - PAYLOAD_OFFSET)));
            one(Scalar::I8).into_iter().chain(words).collect()
        }
    }
}

/// What the collector finds in the word at `at` of the payload of the union `repr`.
fn word_pointer(repr: &Repr, at: u32) -> Pointer {
    let Repr::Union(members) = repr else { return Pointer::Ambiguous };
    if members.iter().any(|m| holds_pointer(m, at)) { Pointer::Ambiguous } else { Pointer::No }
}

/// Whether a member held as `repr` has a pointer at `at`.
#[must_use]
pub fn holds_pointer(repr: &Repr, at: u32) -> bool {
    parts(repr).iter().any(|p| p.offset == at && p.pointer != Pointer::No)
}

/// How the runtime reads a value held as `repr` from a list: the words of `rt_gc::type_info`.
fn held(repr: &Repr) -> u32 {
    match repr {
        Repr::Bool => 1,
        Repr::U8 => 1 << 1,
        Repr::I16 => 1 << 2,
        Repr::I32 => 1 << 3,
        Repr::U32 => 1 << 4,
        Repr::F32 => 1 << 5,
        Repr::I64 => 1 << 6,
        Repr::U64 => 1 << 7,
        Repr::F64 => 1 << 8,
        Repr::Pointer => 1 << 9,
        Repr::BigInt => 1 << 10,
        Repr::Decimal => 1 << 11,
        Repr::Closure => 1 << 12,
        Repr::Optional(value) => HELD_OPTIONAL | held(value),
        Repr::Union(members) => members.iter().fold(HELD_UNION, |all, member| all | held(member)),
        Repr::Any => HELD_UNION,
    }
}

impl ValueLayout {
    /// How the runtime reads it from a list.
    #[must_use]
    pub fn held(&self) -> u32 {
        self.repr.as_ref().map_or(0, held)
    }

    /// How a value of type `ty` is held.
    #[must_use]
    pub fn of(module: &Module, ty: &Type) -> Self {
        let Some(repr) = repr(module, ty) else { return Self { repr: None, size: 0, align: 1, parts: Vec::new() } };
        let (size, align) = repr.layout();
        let parts = parts(&repr);
        Self { repr: Some(repr), size, align, parts }
    }

    /// The offsets of the pointers of a value at `base`, as the collector takes them.
    pub fn pointers(&self, base: u32) -> impl Iterator<Item = u32> + '_ {
        self.parts.iter().filter_map(move |part| match part.pointer {
            Pointer::No => None,
            Pointer::Exact => Some(base + part.offset),
            Pointer::Ambiguous => Some((base + part.offset) | AMBIGUOUS),
        })
    }

    /// The type id that describes an element of an array held so.
    #[must_use]
    pub fn element_kind(&self) -> u32 {
        if self.pointers(0).next().is_none() {
            return kind::RAW;
        }
        match &self.repr {
            Some(Repr::Pointer | Repr::BigInt) => kind::POINTER,
            Some(Repr::Closure) => kind::CLOSURE,
            // An optional `bigint` and an optional closure have their pointers in the words of a union of their size.
            _ if self.size == 2 * WORD => kind::UNION_16,
            _ => kind::UNION_24,
        }
    }
}

/// A field of a shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldLayout {
    /// Its offset from the start of the object.
    pub offset: u32,
    /// The byte and the bit that say it is present, when it is optional.
    pub presence: Option<(u32, u8)>,
    /// How its value is held.
    pub value: ValueLayout,
}

/// The layout of the objects of a shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeLayout {
    /// The name of the type in the whole program: the name of the shape and how its fields are held.
    pub key: String,
    /// The bytes of an object.
    pub size: u32,
    /// The fields, in the order of the shape.
    pub fields: Vec<FieldLayout>,
}

impl ShapeLayout {
    /// The layout of the shape `shape` of `module`.
    #[must_use]
    pub fn of(module: &Module, shape: u32) -> Self {
        let shape = &module.shapes[shape as usize];
        let values: Vec<ValueLayout> = shape.fields.iter().map(|f| ValueLayout::of(module, &f.ty)).collect();
        let specs = shape.fields.iter().zip(&values).map(|(field, value)| FieldSpec {
            name: field.name.clone(),
            repr: value.repr.clone().unwrap_or(Repr::Pointer),
            absence: if field.optional { Absence::Bit } else { Absence::Never },
        });
        let specs: Vec<FieldSpec> = specs.collect();
        let texts: Vec<String> = specs.iter().map(field_text).collect();
        let key = format!("{}{{{}}}", shape.name, texts.join(","));
        let layout = Layout::new(&levels(module, shape.extends, specs), shape.vtable.is_some());
        let fields = layout.fields.into_iter().zip(values).map(|(placed, value)| FieldLayout {
            offset: placed.offset,
            presence: placed.presence.map(|p| (p.offset, 1 << p.bit)),
            value,
        });
        Self { key, size: layout.size, fields: fields.collect() }
    }

    /// The offsets of the pointers of an object, as the collector takes them.
    #[must_use]
    pub fn pointers(&self) -> Vec<u32> {
        self.fields.iter().flat_map(|f| f.value.pointers(f.offset)).collect()
    }
}

/// The fields of a shape, one list per class of its chain from the root down.
fn levels(module: &Module, extends: Option<u32>, mut fields: Vec<FieldSpec>) -> Vec<Vec<FieldSpec>> {
    let mut starts = Vec::new();
    let mut parent = extends.map(|id| &module.shapes[id as usize]);
    while let Some(shape) = parent {
        starts.push(shape.fields.len());
        parent = shape.extends.map(|id| &module.shapes[id as usize]);
    }
    let mut out: Vec<Vec<FieldSpec>> = starts.into_iter().map(|start| fields.split_off(start)).collect();
    out.push(fields);
    out.reverse();
    out
}

fn field_text(field: &FieldSpec) -> String {
    let mark = if field.absence == Absence::Bit { "?" } else { "" };
    format!("{}{mark}", repr_text(&field.repr))
}

/// How a value is held, as a word of a key.
#[must_use]
pub fn repr_text(repr: &Repr) -> String {
    let word = match repr {
        Repr::Bool => "bool",
        Repr::U8 => "u8",
        Repr::I16 => "i16",
        Repr::I32 => "i32",
        Repr::U32 => "u32",
        Repr::F32 => "f32",
        Repr::I64 => "i64",
        Repr::U64 => "u64",
        Repr::F64 => "f64",
        Repr::Pointer => "ptr",
        Repr::BigInt => "bigint",
        Repr::Decimal => "decimal",
        Repr::Closure => "closure",
        Repr::Any => "any",
        Repr::Optional(value) => return format!("optional<{}>", repr_text(value)),
        Repr::Union(members) => {
            let members: Vec<String> = members.iter().map(repr_text).collect();
            return format!("union<{}>", members.join("|"));
        }
    };
    word.to_owned()
}

/// An object of a type without a shape: an array or a promise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltInLayout {
    /// The name of the type in the whole program.
    pub key: String,
    /// The bytes of the object.
    pub size: u32,
    /// The offsets of its pointers.
    pub pointers: Vec<u32>,
    /// For an array, the bytes of an element and how it is held.
    pub places: Vec<u32>,
}

impl BuiltInLayout {
    /// The layout of `array<element>`; none for the arrays of strings, which the runtime makes too: their type is
    /// [`ARRAY_OF_STRINGS`].
    #[must_use]
    pub fn array(module: &Module, element: &Type) -> Option<Self> {
        let key = format!("array<{}>", module.identity(element));
        let pointers = vec![ARRAY_ELEMENTS | AMBIGUOUS];
        let element_layout = ValueLayout::of(module, element);
        let places = vec![element_layout.size, element_layout.held()];
        (*element != Type::Str).then_some(Self { key, size: ARRAY_SIZE, pointers, places })
    }

    /// The layout of `promise<ty>`.
    #[must_use]
    pub fn promise(module: &Module, ty: &Type) -> Self {
        let value = ValueLayout::of(module, ty);
        let pointers = PROMISE_POINTERS.into_iter().chain(value.pointers(PROMISE_VALUE)).collect();
        Self {
            key: format!("promise<{}>", module.identity(ty)),
            size: PROMISE_VALUE + value.size.next_multiple_of(WORD),
            pointers,
            places: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use rt_abi::array::Array;
    use rt_abi::{AMBIGUOUS, layouts};
    use rtc_ir::parser::parse;
    use rtc_ir::{Module, Type};

    use super::{ARRAY_ELEMENTS, BuiltInLayout, ShapeLayout, ValueLayout};

    fn module(text: &str) -> Module {
        parse(&format!("module \"m.ts\"\nfile \"m.ts\"\n{text}")).expect("a module")
    }

    fn offsets(layout: &ValueLayout) -> Vec<u32> {
        layout.parts.iter().map(|p| p.offset).collect()
    }

    #[test]
    fn a_union_is_a_pointer_a_tagged_value_or_a_payload() {
        let module = module(
            "union 0 = str | undefined\nunion 1 = f64 | undefined\nunion 2 = f64 | str\nunion 3 = ptr | str\n\
             union 4 = closure<() -> f64> | i1 | null\nunion 5 = bigint | null\nunion 6 = f64 | i1\n",
        );
        let layouts: Vec<ValueLayout> = (0..7).map(|id| ValueLayout::of(&module, &Type::Union(id))).collect();
        let shapes: Vec<(u32, u32)> = layouts.iter().map(|l| (l.size, l.align)).collect();
        assert_eq!(shapes, [(8, 8), (16, 8), (16, 8), (8, 8), (24, 8), (16, 8), (16, 8)]);
        assert_eq!(layouts.iter().map(offsets).collect::<Vec<_>>()[2..5], [vec![0, 8], vec![0], vec![0, 8, 16]]);
        let pointers: Vec<Vec<u32>> = layouts.iter().map(|l| l.pointers(0).collect()).collect();
        assert_eq!(pointers, [vec![0], vec![], vec![9], vec![0], vec![9, 17], vec![8], vec![]]);
        assert_eq!(layouts.iter().map(ValueLayout::element_kind).collect::<Vec<_>>(), [7, 1, 9, 7, 10, 9, 1]);
    }

    #[test]
    fn the_fields_are_where_the_runtime_places_them() {
        let module = module(
            "shape 0 Base vtable 0 { done: i1, port?: i32 }\n\
             shape 1 Derived extends 0 vtable 1 { done: i1, port?: i32, name: str, run?: closure<() -> void>, n: i16 }\n\
             vtable 0 { }\nvtable 1 extends 0 { }\n",
        );
        let layout = ShapeLayout::of(&module, 1);
        let (byte, word, pointer) = (layouts::Layout::BYTE, layouts::Layout::WORD, layouts::Layout::DOUBLE);
        let two = layouts::Layout { size: 2, align: 2 };
        let expected = layouts::ObjectLayout::new(true)
            .with_fields(&[layouts::Field::new(byte), layouts::Field::with_presence_bit(word)])
            .with_fields(&[
                layouts::Field::new(pointer),
                layouts::Field::with_presence_bit(layouts::Layout::CLOSURE),
                layouts::Field::new(two),
            ]);
        let places: Vec<layouts::Placed> =
            layout.fields.iter().map(|f| layouts::Placed { offset: f.offset, presence: f.presence }).collect();
        assert_eq!((places, layout.size), (expected.fields.clone(), expected.layout().size));
        assert_eq!(layout.key, "Derived{bool,i32?,ptr,closure?,i16}");
        assert_eq!(layout.pointers(), [layout.fields[2].offset, layout.fields[3].offset + 8]);
    }

    #[test]
    fn an_array_points_to_its_elements() {
        let module = module("shape 0 Point { x: f64 }\n");
        let points = BuiltInLayout::array(&module, &Type::Struct(0)).expect("a type of the program");
        assert_eq!((&*points.key, points.size as usize), ("array<Point>", size_of::<Array>()));
        assert_eq!(points.pointers, [ARRAY_ELEMENTS | AMBIGUOUS]);
        assert_eq!(ARRAY_ELEMENTS as usize, offset_of!(Array, elements));
        assert_eq!(BuiltInLayout::array(&module, &Type::Str), None);
    }

    #[test]
    fn a_promise_holds_its_value_after_its_state() {
        let module = module("union 0 = f64 | str\n");
        let number = BuiltInLayout::promise(&module, &Type::F64);
        assert_eq!((&*number.key, number.size, &*number.pointers), ("promise<f64>", 40, &[16, 24][..]));
        let union = BuiltInLayout::promise(&module, &Type::Union(0));
        assert_eq!((&*union.key, union.size, &*union.pointers), ("promise<(f64|str)>", 48, &[16, 24, 41][..]));
        assert_eq!(BuiltInLayout::promise(&module, &Type::Void).size, 32);
    }
}
