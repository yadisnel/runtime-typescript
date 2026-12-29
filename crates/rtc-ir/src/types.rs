//! The types of the IR (009 FR-001, `contracts/ir-types.md`).

/// The type of a value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// A boolean.
    I1,
    /// An 8-bit integer.
    I8,
    /// A 16-bit integer.
    I16,
    /// A 32-bit integer.
    I32,
    /// A 32-bit integer without a sign.
    U32,
    /// A 64-bit integer.
    I64,
    /// A 64-bit integer without a sign.
    U64,
    /// A 32-bit float.
    F32,
    /// A 64-bit float.
    F64,
    /// Any object of the collected heap.
    Ptr,
    /// An address the collector does not own.
    RawPtr,
    /// A string.
    Str,
    /// A `bigint`.
    BigInt,
    /// The digits, the sign and the scale of a `decimal`: 128 bits.
    Decimal,
    /// A `symbol`: an object that is equal to itself only.
    Symbol,
    /// The type of `null`.
    Null,
    /// The type of `undefined`.
    Undefined,
    /// The result of a function that returns nothing.
    Void,
    /// An object of the shape of this index.
    Struct(u32),
    /// A value of one member of the union of this index.
    Union(u32),
    /// An array.
    Array(Box<Type>),
    /// A closure, with the signature of its calls.
    Closure(Box<Signature>),
    /// A promise.
    Promise(Box<Type>),
}

/// The types with one word as their text.
pub const SIMPLE_TYPES: &[(&str, Type)] = &[
    ("i1", Type::I1),
    ("i8", Type::I8),
    ("i16", Type::I16),
    ("i32", Type::I32),
    ("u32", Type::U32),
    ("i64", Type::I64),
    ("u64", Type::U64),
    ("f32", Type::F32),
    ("f64", Type::F64),
    ("ptr", Type::Ptr),
    ("rawptr", Type::RawPtr),
    ("str", Type::Str),
    ("bigint", Type::BigInt),
    ("decimal", Type::Decimal),
    ("symbol", Type::Symbol),
    ("null", Type::Null),
    ("undefined", Type::Undefined),
    ("void", Type::Void),
];

impl Type {
    /// An array of `element`.
    #[must_use]
    pub fn array(element: Type) -> Type {
        Type::Array(Box::new(element))
    }

    /// A promise of `value`.
    #[must_use]
    pub fn promise(value: Type) -> Type {
        Type::Promise(Box::new(value))
    }

    /// A closure called with `params` that gives `ret`.
    #[must_use]
    pub fn closure(params: Vec<Type>, ret: Type) -> Type {
        Type::Closure(Box::new(Signature::new(params, ret)))
    }

    /// Whether it is the type `other`, but for the rest parameters of the functions in them: a function does not know
    /// that its last parameter is one.
    #[must_use]
    pub fn is_held_as(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Array(one), Type::Array(other)) | (Type::Promise(one), Type::Promise(other)) => {
                one.is_held_as(other)
            }
            (Type::Closure(one), Type::Closure(other)) => one.is_held_as(other),
            (one, other) => one == other,
        }
    }

    /// The width in bits of an integer type.
    #[must_use]
    pub fn int_bits(&self) -> Option<u32> {
        match self {
            Type::I1 => Some(1),
            Type::I8 => Some(8),
            Type::I16 => Some(16),
            Type::I32 | Type::U32 => Some(32),
            Type::I64 | Type::U64 => Some(64),
            _ => None,
        }
    }

    /// Whether it is `f32` or `f64`.
    #[must_use]
    pub fn is_float(&self) -> bool {
        matches!(self, Type::F32 | Type::F64)
    }

    /// Whether its values are pointers to one collected object: what `cast` converts and `icmp.eq` compares.
    #[must_use]
    pub fn is_object(&self) -> bool {
        matches!(self, Type::Ptr | Type::Struct(_) | Type::Array(_) | Type::Promise(_))
    }

    /// The shapes and the unions the type names, itself and its parts.
    pub fn visit(&self, f: &mut impl FnMut(&Type)) {
        f(self);
        match self {
            Type::Array(inner) | Type::Promise(inner) => inner.visit(f),
            Type::Closure(signature) => signature.visit(f),
            _ => {}
        }
    }
}

/// The parameters and the result of a function.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    /// The types of the parameters.
    pub params: Vec<Type>,
    /// The type of the result, `void` for none.
    pub ret: Type,
    /// Whether the last parameter is an array with the arguments from its place on, which the caller of a closure makes.
    pub rest: bool,
    /// Whether the first parameter is `this`, which a call of the function as a member gives.
    pub receiver: bool,
}

/// What goes before the type of `this` in the text format.
pub(crate) const RECEIVER: &str = "this";

/// What goes before the type of a rest parameter in the text format.
pub(crate) const REST: &str = "rest";

impl Signature {
    /// The signature of a function without a rest parameter.
    #[must_use]
    pub fn new(params: Vec<Type>, ret: Type) -> Self {
        Self { params, ret, rest: false, receiver: false }
    }

    /// The same one, whose last parameter is a rest one when `rest` says so.
    #[must_use]
    pub fn with_rest(self, rest: bool) -> Self {
        Self { rest, ..self }
    }

    /// The same one, whose first parameter is `this` when `receiver` says so.
    #[must_use]
    pub fn with_receiver(self, receiver: bool) -> Self {
        Self { receiver, ..self }
    }

    /// The type of `this`; none when no parameter is it.
    #[must_use]
    pub fn this(&self) -> Option<&Type> {
        self.params.first().filter(|_| self.receiver)
    }

    /// The same one without the parameter that is `this`.
    #[must_use]
    pub fn without_receiver(&self) -> Self {
        Self { params: self.params[usize::from(self.receiver)..].to_vec(), receiver: false, ..self.clone() }
    }

    /// How many parameters go before the rest one: all of them without it.
    #[must_use]
    pub fn plain(&self) -> usize {
        self.params.len() - usize::from(self.rest)
    }

    /// The type of the argument at `position`; none past the last parameter.
    #[must_use]
    pub fn argument(&self, position: usize) -> Option<&Type> {
        match self.params.get(position.min(self.plain())) {
            Some(Type::Array(element)) if self.rest && position >= self.plain() => Some(element),
            param => param,
        }
    }

    /// Whether a function with this signature is held as one with the signature `other`.
    #[must_use]
    pub fn is_held_as(&self, other: &Self) -> bool {
        let is_same = |(one, other): (&Type, &Type)| one.is_held_as(other);
        self.params.len() == other.params.len()
            && self.params.iter().chain([&self.ret]).zip(other.params.iter().chain([&other.ret])).all(is_same)
    }

    /// Calls `f` with every type of the signature and their parts.
    pub fn visit(&self, f: &mut impl FnMut(&Type)) {
        for ty in self.params.iter().chain([&self.ret]) {
            ty.visit(f);
        }
    }
}
