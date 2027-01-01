//! Interned types: each distinct type is stored once and named by a [`TypeId`], so equal types compare by
//! their ids and the relation cache can key on them.

use crate::tuples::TupleShape;
use crate::type_order::{Declared, Orders};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::layers::{LayeredMap, LayeredSet, LayeredVec};

/// An interned type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(u32);

impl TypeId {
    /// The number of the type in the interner that made it.
    #[must_use]
    pub fn index(self) -> u32 {
        self.0
    }

    /// The type of the number that [`TypeId::index`] gave.
    pub(crate) fn from_index(index: u32) -> Self {
        Self(index)
    }
}

/// A property of an object type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Property {
    /// The property's name.
    pub name: String,
    /// Its declared type, without the `undefined` an optional property adds when read.
    pub ty: TypeId,
    /// Whether it is optional (`x?: T`).
    pub optional: bool,
    /// Whether it is readonly.
    pub readonly: bool,
    /// Who may read it: anyone, or the members of the class that declares it (and of its subclasses, if protected).
    pub access: Access,
    /// Where it lives, which says what a copy of its object gets.
    pub place: Place,
    /// What writing it takes, when it is an accessor whose setter differs from its getter.
    pub setter: Option<Setter>,
    /// The literal type of its key when that is not the text of its name: `0` in `{ 0: T }`, or a member of an enum.
    pub key: Option<TypeId>,
}

/// The setter of a pair of accessors that differs from its getter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Setter {
    /// The type of the values it takes.
    pub ty: TypeId,
    /// Who may write it.
    pub access: Access,
}

impl Property {
    /// The property `name` that an object literal lacks and one beside it has. It reads as `undefined`.
    #[must_use]
    pub fn absent(name: impl Into<String>) -> Self {
        Self { optional: true, place: Place::Absent, ..Self::new(name, well_known::UNDEFINED) }
    }

    /// A public property, neither optional nor readonly.
    #[must_use]
    pub fn new(name: impl Into<String>, ty: TypeId) -> Self {
        Self {
            name: name.into(),
            ty,
            optional: false,
            readonly: false,
            access: Access::Public,
            place: Place::Own,
            setter: None,
            key: None,
        }
    }

    /// The same property written through a setter that takes a `ty` and that `access` may use.
    #[must_use]
    pub fn with_setter(self, ty: TypeId, access: Access) -> Self {
        let setter = Some(Setter { ty, access }).filter(|setter| (setter.ty, setter.access) != (self.ty, self.access));
        Self { setter, ..self }
    }

    /// The types it names: what reading it gives and what writing it takes, if that is another.
    fn types(&self) -> impl Iterator<Item = TypeId> + '_ {
        [self.ty].into_iter().chain(self.setter.map(|setter| setter.ty))
    }

    /// The property that `{ ...object }` and the rest of a pattern make of this one: a writable value. One with only a
    /// setter gives `undefined`.
    #[must_use]
    pub fn copied(self) -> Self {
        let ty = if self.place == Place::SetOnly { well_known::UNDEFINED } else { self.ty };
        Self { ty, readonly: false, place: Place::Own, setter: None, ..self }
    }
}

/// Where a property lives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    /// In the object itself.
    #[default]
    Own,
    /// In the object itself, with a setter and no getter.
    SetOnly,
    /// On the prototype, as the methods and the accessors of a class: copies leave it out.
    Prototype,
    /// In no value: an object literal has it in its type because a literal beside it has the property.
    Absent,
}

/// Who may read a property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Access {
    /// Anyone.
    #[default]
    Public,
    /// The members of the class of this index in the checker's table of classes; such a property makes the type
    /// nominal: only a type from the same declaration has it.
    Private(u32),
    /// The members of the class of this index and of its subclasses; nominal like a private property.
    Protected(u32),
}

impl Access {
    /// The class whose members may read the property, when not everyone may.
    #[must_use]
    pub fn owner(self) -> Option<u32> {
        match self {
            Self::Public => None,
            Self::Private(class) | Self::Protected(class) => Some(class),
        }
    }
}

/// A parameter of a signature.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Parameter {
    /// The parameter's name, for messages.
    pub name: String,
    /// Its type; for a rest parameter, the array type.
    pub ty: TypeId,
    /// Whether it is optional or has a default.
    pub optional: bool,
    /// Whether it is a rest parameter.
    pub rest: bool,
}

/// The member under which an object type keeps its construct signatures (`new (s: string): T`), as the type of a
/// function with them: a key no program can write.
pub const CONSTRUCT_KEY: &str = "\u{1}new";

/// The member that holds the construct signatures of an abstract class or an `abstract new` type, which cannot be
/// constructed directly.
pub const ABSTRACT_CONSTRUCT_KEY: &str = "\u{1}abstract new";

/// Whether a property holds construct signatures.
#[must_use]
pub fn is_construct_key(name: &str) -> bool {
    name == CONSTRUCT_KEY || name == ABSTRACT_CONSTRUCT_KEY
}

/// The construct signatures of an object type with `properties` whose values are functions that make objects: it has
/// nothing else, or it has the `prototype` of a class.
#[must_use]
pub fn made_by(properties: &[Property]) -> Option<TypeId> {
    let construct = properties.iter().find(|property| is_construct_key(&property.name))?;
    (properties.len() == 1 || prototype_of(properties).is_some()).then_some(construct.ty)
}

/// The type of the `prototype` of the static side of a class, which has `properties`.
fn prototype_of(properties: &[Property]) -> Option<TypeId> {
    let is_class = properties.iter().any(|property| is_construct_key(&property.name));
    properties.iter().find(|property| is_class && property.name == "prototype").map(|property| property.ty)
}

/// What messages write for the type of a function's result inside that type: the type itself has no name.
pub const OWN_RESULT: &str = "...";

/// The member that holds the type of an index signature by number (`[index: number]: T`).
pub const NUMBER_INDEX_KEY: &str = "\u{1}[number]";

/// The member that holds the type of an index signature by string (`[key: string]: T`).
pub const STRING_INDEX_KEY: &str = "\u{1}[string]";

/// Whether a member is one no program can write: construct or index signatures.
#[must_use]
pub fn is_signature_key(name: &str) -> bool {
    name.starts_with('\u{1}')
}

/// Whether a member stands for an index signature.
pub(crate) fn is_index_key(name: &str) -> bool {
    name == NUMBER_INDEX_KEY || name == STRING_INDEX_KEY || name.starts_with(crate::template_indexes::TEMPLATE_INDEX)
}

/// A call signature.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    /// The parameters, in order.
    pub params: Vec<Parameter>,
    /// The return type.
    pub ret: TypeId,
    /// The type parameters of a generic signature, inferred at each call.
    pub type_params: Vec<u32>,
    /// What a call tells about one of its arguments or its receiver (`x is T`, `asserts x`), if anything.
    pub predicate: Option<Predicate>,
    /// Whether it is declared as a method: its parameters then relate in either direction, unlike a function's.
    pub method: bool,
    /// The type its `this` parameter declares, which its receiver must have at each call. It is no argument.
    pub this: Option<TypeId>,
    /// Whether its result has literals that no annotation says: they widen where a variable takes them.
    pub is_fresh: bool,
}

impl Signature {
    /// The signature of a function value with these parameters and this result.
    #[must_use]
    pub fn new(params: Vec<Parameter>, ret: TypeId) -> Self {
        Self { params, ret, type_params: Vec::new(), predicate: None, method: false, this: None, is_fresh: false }
    }
}

/// What a type predicate is about: a parameter, by position, or the receiver of a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PredicateTarget {
    /// `this is T`.
    This,
    /// `x is T`, with `x` the parameter at this position.
    Param(usize),
}

/// A type predicate: `x is T` for a call that returns `true` when `x` is a `T`; `asserts x is T` (or `asserts x`)
/// for a call that returns only when it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Predicate {
    /// What it is about.
    pub target: PredicateTarget,
    /// The type it tells, or none for `asserts x`, which tells that `x` is truthy.
    pub ty: Option<TypeId>,
    /// Whether the call asserts it instead of returning it.
    pub asserts: bool,
}

impl Signature {
    /// The number of arguments a call needs at least.
    #[must_use]
    pub fn min_args(&self) -> usize {
        self.params.iter().take_while(|p| !p.optional && !p.rest).count()
    }

    /// The number of arguments a call may pass at most, `None` with a rest parameter.
    #[must_use]
    pub fn max_args(&self) -> Option<usize> {
        if self.params.iter().any(|p| p.rest) { None } else { Some(self.params.len()) }
    }
}

/// A type of the subset.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// The type of an expression whose error was reported: it relates to everything, so one error is reported once.
    Error,
    /// `unknown`.
    Unknown,
    /// `never`.
    Never,
    /// `void`.
    Void,
    /// `undefined`.
    Undefined,
    /// `null`.
    Null,
    /// `boolean`.
    Boolean,
    /// `number`.
    Number,
    /// A native numeric type of rt: `i32`, `i64`, `u8`, `u32`, `u64` or `f32`.
    Native(crate::numeric::Native),
    /// `string`.
    String,
    /// `bigint`.
    BigInt,
    /// `symbol`, `unique symbol` included.
    Symbol,
    /// `object`: any value that is not a primitive.
    NonPrimitive,
    /// A boolean literal type.
    BooleanLiteral(bool),
    /// A number literal type, by the bits of its value.
    NumberLiteral(u64),
    /// A `bigint` literal type: the digits of its value in decimal, with its sign and without zeros before them.
    BigIntLiteral(String),
    /// A string literal type.
    StringLiteral(String),
    /// The texts with a value of each part between two of `texts`, one more than the parts: `` `id-${string}` ``.
    Template {
        /// What is written.
        texts: Vec<String>,
        /// The types of what goes between.
        parts: Vec<TypeId>,
    },
    /// An object type: its properties sorted by name, and its call signatures.
    Object {
        /// The properties, sorted by name.
        properties: Vec<Property>,
        /// The call signatures.
        calls: Vec<Signature>,
    },
    /// An array type.
    Array {
        /// The element type.
        element: TypeId,
        /// Whether it is `readonly T[]`.
        readonly: bool,
    },
    /// A tuple type.
    Tuple {
        /// The element types.
        elements: Vec<TypeId>,
        /// Whether it is readonly.
        readonly: bool,
        /// Which elements a value may leave out.
        shape: TupleShape,
    },
    /// A union of two or more members, sorted by id, none of them a union.
    Union(Vec<TypeId>),
    /// A member of an enum: nominal, it fits the primitive of its value.
    EnumMember {
        /// The enum's index.
        enum_id: u32,
        /// The member's name.
        name: String,
        /// Its value: a number or a string literal type, `number` for a computed one.
        value: TypeId,
    },
    /// A type parameter, by its index among the program's type parameters; its constraint is kept by the
    /// interner, so relations can see it.
    Param(u32),
    /// A generic type with its type arguments, kept as a reference and expanded only where its structure is
    /// needed, so a recursive generic type stays finite.
    Instance {
        /// The generic's index in the interner's table of generics.
        generic: u32,
        /// Its type arguments, one per type parameter.
        args: Vec<TypeId>,
    },
    /// The value of a class, its static side: the class's index in the checker's table of classes, which holds its
    /// construct signature, its statics and its instance type.
    Class(u32),
    /// The types a value is of at once, when they do not make one type: a part is a type parameter (`T & object`), or a
    /// primitive has members (`string & { tag: 1 }`).
    Intersection(Vec<TypeId>),
    /// A utility type of the library applied to arguments that name type parameters (`NonNullable<T>`): the
    /// checker works it out once an instantiation gives them types; until then it relates as the error type.
    Utility {
        /// The utility's name.
        name: String,
        /// Its type arguments.
        args: Vec<TypeId>,
    },
}

impl Type {
    /// Whether the type is `string`, a literal of it or a template literal type.
    #[must_use]
    pub fn is_text(&self) -> bool {
        matches!(self, Self::String | Self::Template { .. } | Self::StringLiteral(_))
    }
}

/// How deep inside another type a type is written out before it is cut to `...`.
const DISPLAY_DEPTH: usize = 8;

/// A generic alias, interface or class: its name, its type parameters and its body.
#[derive(Clone, Debug)]
struct GenericDef {
    name: String,
    params: Vec<u32>,
    body: TypeId,
}

/// A type for each of some type parameters.
type Substitution = Vec<(u32, TypeId)>;

/// The number of the first type parameter a substitution renamed; those the program declares count up from zero.
const FIRST_RENAMED: u32 = 1 << 31;

/// The types of the library that declare the members of values of the language, once it is open.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ValueTypes {
    /// The generic `Array`.
    pub array: Option<u32>,
    /// The generic `ReadonlyArray`.
    pub readonly_array: Option<u32>,
    /// The type `String`.
    pub string: Option<TypeId>,
}

/// The table of interned types.
#[derive(Clone, Debug)]
pub struct Interner {
    types: LayeredVec<Type>,
    /// What tells which of them goes first in a union.
    pub(crate) places: Orders,
    /// Whether each of them holds a utility type that waits for its arguments.
    utilities: LayeredVec<bool>,
    /// The parts of each large union that is their intersection.
    pub(crate) crossed: LayeredMap<TypeId, Vec<TypeId>>,
    ids: LayeredMap<Type, TypeId>,
    names: LayeredMap<TypeId, String>,
    /// The types whose name comes from a declaration of the library.
    library_named: LayeredSet<TypeId>,
    /// The object types that the program writes as they are.
    written: LayeredSet<TypeId>,
    /// The constraint of each type parameter that has one.
    constraints: LayeredMap<u32, TypeId>,
    /// The default of each type parameter that has one.
    defaults: LayeredMap<u32, TypeId>,
    /// What is known of each indexed access type that waits for a type parameter.
    bounds: LayeredMap<TypeId, crate::indexed_types::Bounds>,
    /// What each mapped type that waits for a type parameter gives for any of its keys.
    pub(crate) templates: LayeredMap<TypeId, crate::mapped_relations::Template>,
    /// The type parameters that a type names anywhere inside, with their names, of those asked for.
    params: LayeredMap<TypeId, Arc<[(u32, String)]>>,
    /// The type parameters renamed so that a substitution does not capture them: what each was declared as.
    renamed: LayeredVec<u32>,
    /// The new name of each type parameter in the substitution that would have captured it.
    renamings: LayeredMap<(u32, Substitution), u32>,
    /// The instantiations made so far: a type and its substitution, and the result.
    instances: LayeredMap<(TypeId, Vec<(u32, TypeId)>), TypeId>,
    /// The type arguments that gave each expanded type; none when several lists gave the same one.
    origins: LayeredMap<TypeId, Option<Vec<(u32, TypeId)>>>,
    /// The generic type and the type arguments an expanded object comes from; none when several give it.
    opened: LayeredMap<TypeId, Option<(u32, Vec<TypeId>)>>,
    /// The generic types, by index.
    generics: LayeredVec<GenericDef>,
    /// The tuples that fitted an array that can be written: the types of their elements, and that of the array's.
    written_as_lists: LayeredSet<(Vec<TypeId>, TypeId)>,
    /// The tuples given to a type parameter whose constraint is such an array, with the parameter.
    lists_of_params: LayeredSet<(u32, Vec<TypeId>, TypeId)>,
    /// The type parameters whose values fitted such an array.
    params_as_lists: LayeredSet<u32>,
    /// The type parameters given to another whose constraint is such an array, with the other.
    params_of_params: LayeredSet<(u32, u32)>,
    /// The library's `Iterable`, once its declarations are read: an array, a tuple or a string is one.
    iterable: Option<u32>,
    /// The library's `Array`, `ReadonlyArray` and `String`, whose members the values of the language have.
    values: ValueTypes,
    /// The library's `Promise` and `PromiseLike`.
    promises: Vec<u32>,
    /// Whether a frozen type was found to be a promise, or to be none, since it was frozen.
    has_other_promises: bool,
    /// The library's `IteratorReturnResult`.
    last_step: Option<u32>,
    /// The static side of each class, by the class's index: an object with its statics and its construct signature.
    class_shapes: LayeredMap<u32, TypeId>,
    /// The class that each class extends, by their indexes.
    class_bases: LayeredMap<u32, u32>,
    /// The public members that each class of `std/` has and the interface whose place it takes does not ask for
    /// (`open_classes.rs`), by the class's index.
    pub(crate) left_out: LayeredMap<u32, std::collections::BTreeSet<String>>,
    /// Each of those classes by the type of its instances.
    pub(crate) open_bodies: LayeredMap<TypeId, u32>,
    /// The order in which each object type first declared its properties (`order.rs`).
    pub(crate) orders: LayeredMap<TypeId, Vec<String>>,
    /// The order in which the program first writes the members of each union with names in it (`order.rs`).
    pub(crate) name_orders: LayeredMap<TypeId, Vec<TypeId>>,
    /// What reads the types that wait where they are written, once the program is checked.
    pub(crate) reader: Option<crate::waiting_reader::Reader>,
}

/// The ids of the types every program uses, interned first in this order.
pub mod well_known {
    use super::TypeId;

    /// [`super::Type::Error`].
    pub const ERROR: TypeId = TypeId(0);
    /// [`super::Type::Unknown`].
    pub const UNKNOWN: TypeId = TypeId(1);
    /// [`super::Type::Never`].
    pub const NEVER: TypeId = TypeId(2);
    /// [`super::Type::Void`].
    pub const VOID: TypeId = TypeId(3);
    /// [`super::Type::Undefined`].
    pub const UNDEFINED: TypeId = TypeId(4);
    /// [`super::Type::Null`].
    pub const NULL: TypeId = TypeId(5);
    /// [`super::Type::Boolean`].
    pub const BOOLEAN: TypeId = TypeId(6);
    /// [`super::Type::Number`].
    pub const NUMBER: TypeId = TypeId(7);
    /// [`super::Type::String`].
    pub const STRING: TypeId = TypeId(8);
    /// [`super::Type::BigInt`].
    pub const BIGINT: TypeId = TypeId(9);
    /// `true`.
    pub const TRUE: TypeId = TypeId(10);
    /// `false`.
    pub const FALSE: TypeId = TypeId(11);
    /// [`super::Type::Symbol`].
    pub const SYMBOL: TypeId = TypeId(12);
    /// [`super::Type::NonPrimitive`].
    pub const NON_PRIMITIVE: TypeId = TypeId(13);
}

/// The types with a number of their own, in its order (`well_known`).
const WELL_KNOWN: [Type; 14] = [
    Type::Error,
    Type::Unknown,
    Type::Never,
    Type::Void,
    Type::Undefined,
    Type::Null,
    Type::Boolean,
    Type::Number,
    Type::String,
    Type::BigInt,
    Type::BooleanLiteral(true),
    Type::BooleanLiteral(false),
    Type::Symbol,
    Type::NonPrimitive,
];

impl Default for Interner {
    fn default() -> Self {
        let mut interner = Interner {
            crossed: LayeredMap::default(),
            types: LayeredVec::default(),
            places: Orders::default(),
            utilities: LayeredVec::default(),
            ids: LayeredMap::default(),
            names: LayeredMap::default(),
            library_named: LayeredSet::default(),
            written: LayeredSet::default(),
            constraints: LayeredMap::default(),
            bounds: LayeredMap::default(),
            defaults: LayeredMap::default(),
            templates: LayeredMap::default(),
            renamed: LayeredVec::default(),
            renamings: LayeredMap::default(),
            instances: LayeredMap::default(),
            origins: LayeredMap::default(),
            opened: LayeredMap::default(),
            generics: LayeredVec::default(),
            written_as_lists: LayeredSet::default(),
            lists_of_params: LayeredSet::default(),
            params_as_lists: LayeredSet::default(),
            params: LayeredMap::default(),
            params_of_params: LayeredSet::default(),
            iterable: None,
            values: ValueTypes::default(),
            promises: Vec::new(),
            has_other_promises: false,
            last_step: None,
            class_shapes: LayeredMap::default(),
            class_bases: LayeredMap::default(),
            left_out: LayeredMap::default(),
            open_bodies: LayeredMap::default(),
            orders: LayeredMap::default(),
            name_orders: LayeredMap::default(),
            reader: None,
        };
        for ty in WELL_KNOWN {
            interner.intern(ty);
        }
        interner
    }
}

impl Interner {
    /// The tuples that fitted an array that can be written since the table was frozen, as [`Self::written_as_lists`].
    pub fn later_written_as_lists(&self) -> impl Iterator<Item = (&[TypeId], TypeId)> {
        self.written_as_lists.iter_own().map(|((elements, element), ())| (elements.as_slice(), *element))
    }

    /// Moves every type to a layer that the copies of this table share from now on. A copy costs nothing then, and what
    /// it adds is its own: two copies may give one id to different types.
    pub fn freeze(&mut self) {
        self.has_other_promises = false;
        self.types.freeze();
        self.utilities.freeze();
        self.crossed.freeze();
        self.ids.freeze();
        self.names.freeze();
        self.library_named.freeze();
        self.written.freeze();
        self.constraints.freeze();
        self.defaults.freeze();
        self.bounds.freeze();
        self.templates.freeze();
        self.renamed.freeze();
        self.renamings.freeze();
        self.instances.freeze();
        self.origins.freeze();
        self.opened.freeze();
        self.generics.freeze();
        self.written_as_lists.freeze();
        self.lists_of_params.freeze();
        self.params_as_lists.freeze();
        self.params.freeze();
        self.params_of_params.freeze();
        self.class_shapes.freeze();
        self.class_bases.freeze();
        self.left_out.freeze();
        self.open_bodies.freeze();
        self.orders.freeze();
        self.name_orders.freeze();
        self.places.freeze();
    }

    /// The id of `ty`, interning it the first time.
    ///
    /// # Panics
    ///
    /// With more than `u32::MAX` distinct types, which no program reaches.
    pub fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(id) = self.ids.get(&ty) {
            return *id;
        }
        let id = TypeId(u32::try_from(self.types.len()).expect("fewer than 2^32 types"));
        self.utilities.push(self.holds_utility(&ty));
        self.types.push(ty.clone());
        self.ids.insert(ty, id);
        id
    }

    /// Every type, to change what some of them are once the checker is done.
    pub(crate) fn all_mut(&mut self) -> impl Iterator<Item = &mut Type> {
        self.params = LayeredMap::default();
        self.types.iter_mut()
    }

    /// How many types there are: their numbers are those below it.
    #[must_use]
    pub fn count(&self) -> usize {
        self.types.len()
    }

    /// The type of `id`.
    #[must_use]
    pub fn get(&self, id: TypeId) -> &Type {
        self.types.at(id.0 as usize)
    }

    /// The union of `members`: nested unions are flattened, duplicates and `never` dropped, and a single member is
    /// itself. Literals of a primitive that is a member are absorbed by it, and `true | false` is `boolean`, as the
    /// official compiler reduces unions.
    pub fn union(&mut self, members: &[TypeId]) -> TypeId {
        let mut flat = Vec::new();
        for member in members {
            match self.get(*member) {
                Type::Union(inner) => flat.extend(inner.iter().copied()),
                Type::Never => {}
                _ => flat.push(*member),
            }
        }
        if flat.contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        if flat.contains(&well_known::UNKNOWN) {
            return well_known::UNKNOWN;
        }
        if flat.contains(&well_known::TRUE) && flat.contains(&well_known::FALSE) {
            flat.push(well_known::BOOLEAN);
        }
        let wide = [well_known::BOOLEAN, well_known::NUMBER, well_known::BIGINT, well_known::STRING];
        let [has_boolean, has_number, has_bigint, has_string] = wide.map(|id| flat.contains(&id));
        let mut kept: Vec<TypeId> = flat
            .iter()
            .copied()
            .filter(|id| match self.get(*id) {
                Type::BooleanLiteral(_) => !has_boolean,
                Type::NumberLiteral(_) => !has_number,
                Type::BigIntLiteral(_) => !has_bigint,
                Type::StringLiteral(_) | Type::Template { .. } => !has_string,
                _ => true,
            })
            .collect();
        self.drop_texts_of_templates(&mut kept);
        let whole = kept.clone();
        kept.retain(|id| !self.adds_nothing_to(*id, &whole));
        kept.sort_unstable_by(|a, b| self.place_order(*a, *b));
        kept.dedup();
        match kept.len() {
            0 => well_known::NEVER,
            1 => kept[0],
            _ => self.intern(Type::Union(kept)),
        }
    }

    /// How few arguments a function takes: the last parameters may be left out when they take `void`.
    pub(crate) fn least_arguments(&self, signature: &Signature) -> usize {
        let required = &signature.params[..signature.min_args()];
        let takes_void = |p: &&Parameter| self.members(p.ty).contains(&well_known::VOID);
        required.len() - required.iter().rev().take_while(takes_void).count()
    }

    /// Whether `id` is a `T & object` beside its `T` among `members`, which says nothing that `T` does not. A branded
    /// primitive stays beside the type of its brand: `{ id: 1 } | ({ id: 1 } & number)` has numbers.
    fn adds_nothing_to(&self, id: TypeId, members: &[TypeId]) -> bool {
        let Type::Intersection(parts) = self.get(id) else { return false };
        let is_primitive = |part: &TypeId| {
            matches!(self.get(*part), Type::Number | Type::String | Type::BigInt | Type::Boolean | Type::Symbol)
                || matches!(self.get(*part), Type::Native(_) | Type::Template { .. } | Type::EnumMember { .. })
                || matches!(self.get(*part), Type::NumberLiteral(_) | Type::StringLiteral(_) | Type::BigIntLiteral(_))
        };
        let is_object = |part: &TypeId| {
            matches!(self.get(*part), Type::Object { .. } | Type::Instance { .. } | Type::Class(_))
                || matches!(self.get(*part), Type::Array { .. } | Type::Tuple { .. })
        };
        let is_branded = parts.iter().any(is_primitive);
        parts.iter().any(|part| members.contains(part) && !(is_branded && is_object(part)))
    }

    /// Drops from the members of a union the literals that a template literal type of it has.
    fn drop_texts_of_templates(&mut self, members: &mut Vec<TypeId>) {
        let is_template = |id: &TypeId| matches!(self.get(*id), Type::Template { .. }) && !self.waits(*id);
        // By how each one begins: the addresses of an application are as many as its pages, and so are their templates.
        let mut templates: BTreeMap<usize, HashMap<String, Vec<TypeId>>> = BTreeMap::new();
        for id in members.iter().filter(|id| is_template(id)) {
            let Type::Template { texts, .. } = self.get(*id) else { continue };
            let start = &texts[0];
            templates.entry(start.len()).or_default().entry(start.clone()).or_default().push(*id);
        }
        if templates.is_empty() {
            return;
        }
        members.retain(|id| {
            let Type::StringLiteral(text) = self.get(*id) else { return true };
            let starts = templates.range(..=text.len()).filter_map(|(length, alike)| alike.get(text.get(..*length)?));
            let near: Vec<TypeId> = starts.flatten().copied().collect();
            !near.into_iter().any(|template| self.text_fits(*id, template))
        });
    }

    /// Notes that a tuple of `elements` fits an array of `element` that can be written.
    pub(crate) fn note_written_as_list(&mut self, elements: &[TypeId], element: TypeId) {
        self.written_as_lists.insert((elements.to_vec(), element), ());
    }

    /// Notes that `param`, whose constraint is an array of `element` that can be written, is a tuple of `elements`
    /// somewhere: the code that has values of `param` writes in one only as such an array.
    pub(crate) fn note_list_of_param(&mut self, param: u32, elements: Vec<TypeId>, element: TypeId) {
        self.lists_of_params.insert((param, elements, element), ());
    }

    /// Notes that a value of `param` fits an array that can be written.
    pub(crate) fn note_param_as_list(&mut self, param: u32) {
        self.params_as_lists.insert(param, ());
    }

    /// Notes that `own` is given for `param`, whose constraint is an array that can be written: a value of `own` is
    /// one where a value of `param` is.
    pub(crate) fn note_param_of_param(&mut self, own: u32, param: u32) {
        self.params_of_params.insert((own, param), ());
    }

    /// The type parameters whose values are arrays that can be written somewhere, there or as another's.
    fn params_written(&self) -> HashSet<u32> {
        let mut written: HashSet<u32> = self.params_as_lists.iter().map(|(param, ())| *param).collect();
        loop {
            let before = written.len();
            for ((own, param), ()) in self.params_of_params.iter() {
                if written.contains(param) {
                    written.insert(*own);
                }
            }
            if written.len() == before {
                return written;
            }
        }
    }

    /// The elements of each tuple that was found to fit an array that can be written, with the element of the array.
    pub fn written_as_lists(&self) -> impl Iterator<Item = (&[TypeId], TypeId)> {
        let written = self.params_written();
        let given = self.lists_of_params.iter().filter(move |((param, ..), ())| written.contains(param));
        let given = given.map(|((_, elements, element), ())| (elements, element));
        let noted = self.written_as_lists.iter().map(|((elements, element), ())| (elements, element));
        noted.chain(given).map(|(elements, element)| (elements.as_slice(), *element))
    }

    /// The members of `id`: its members when it is a union, itself otherwise.
    #[must_use]
    pub fn members(&self, id: TypeId) -> Vec<TypeId> {
        match self.get(id) {
            Type::Union(members) => members.clone(),
            _ => vec![id],
        }
    }

    /// The type a literal widens to in a mutable location (`let`, an array element, a property of a fresh object):
    /// its primitive, member by member.
    pub fn widen(&mut self, id: TypeId) -> TypeId {
        let widened: Vec<TypeId> = self
            .members(id)
            .into_iter()
            .map(|member| match self.get(member) {
                Type::BooleanLiteral(_) => well_known::BOOLEAN,
                Type::NumberLiteral(_) => well_known::NUMBER,
                Type::BigIntLiteral(_) => well_known::BIGINT,
                Type::StringLiteral(_) => well_known::STRING,
                _ => member,
            })
            .collect();
        self.union(&widened)
    }

    /// Whether the program has native numeric types: the environment declares them.
    #[must_use]
    pub(crate) fn has_native(&self) -> bool {
        self.ids.contains(&Type::Native(crate::numeric::Native::I32))
    }

    /// `id` without `undefined`.
    pub fn without_undefined(&mut self, id: TypeId) -> TypeId {
        let kept: Vec<TypeId> = self.members(id).into_iter().filter(|m| *m != well_known::UNDEFINED).collect();
        self.union(&kept)
    }

    /// A property with the type parameters of its types replaced.
    fn substitute_property(&mut self, property: Property, map: &[(u32, TypeId)]) -> Property {
        let ty = self.substitute(property.ty, map);
        let setter = property.setter.map(|setter| Setter { ty: self.substitute(setter.ty, map), ..setter });
        Property { ty, setter, ..property }
    }

    /// The body of a generic type with its parameters replaced.
    pub(crate) fn instance_body(&mut self, generic: u32, map: &[(u32, TypeId)]) -> TypeId {
        let body = self.generic_body(generic);
        self.substitute(body, map)
    }

    /// Adds the types `id` is made of to `pending`, those of its signatures included.
    pub(crate) fn push_parts(&self, id: TypeId, pending: &mut Vec<TypeId>) {
        match self.get(id) {
            Type::Array { element, .. } => pending.push(*element),
            Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => {
                pending.extend(elements);
            }
            Type::Object { properties, calls } => {
                pending.extend(properties.iter().flat_map(Property::types));
                let told = |c: &Signature| c.predicate.as_ref().and_then(|p| p.ty);
                pending.extend(
                    calls
                        .iter()
                        .flat_map(|c| c.params.iter().map(|p| p.ty).chain(c.this).chain([c.ret]).chain(told(c))),
                );
            }
            Type::Instance { args, .. } | Type::Utility { args, .. } | Type::Template { parts: args, .. } => {
                pending.extend(args);
            }
            _ => {}
        }
    }

    /// What `find` gives for `id`, the type parameters that it names anywhere inside with their names, found once.
    pub fn params_with(&mut self, id: TypeId, find: impl FnOnce(&Self) -> Vec<(u32, String)>) -> Arc<[(u32, String)]> {
        if let Some(known) = self.params.get(&id) {
            return known.clone();
        }
        let found: Arc<[(u32, String)]> = find(self).into();
        self.params.insert(id, found.clone());
        found
    }

    /// Whether `id` holds a type parameter somewhere: in itself, an element, a member, a property or a type
    /// argument. Each type is visited once, so a recursive type is walked in linear time.
    #[must_use]
    pub fn mentions_param(&self, id: TypeId) -> bool {
        let mut seen = HashSet::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            match self.get(current) {
                Type::Param(_) => return true,
                Type::Array { element, .. } => pending.push(*element),
                Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => {
                    pending.extend(elements);
                }
                Type::Object { properties, .. } => pending.extend(properties.iter().flat_map(Property::types)),
                Type::Instance { args, .. } | Type::Utility { args, .. } | Type::Template { parts: args, .. } => {
                    pending.extend(args);
                }
                _ => {}
            }
        }
        false
    }

    /// Whether `id` names one of `params` anywhere, in the signatures it holds too.
    #[must_use]
    pub fn mentions_any(&self, id: TypeId, params: &[u32]) -> bool {
        let mut seen = HashSet::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            if matches!(self.get(current), Type::Param(param) if params.contains(param)) {
                return true;
            }
            self.push_parts(current, &mut pending);
        }
        false
    }

    /// The type parameters a type names, in the order met, not looking inside generic instances.
    #[must_use]
    pub fn params_in(&self, id: TypeId) -> Vec<u32> {
        let mut seen = HashSet::new();
        let mut params = Vec::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if !seen.insert(current) {
                continue;
            }
            match self.get(current) {
                Type::Param(param) if !params.contains(param) => params.push(*param),
                Type::Array { element, .. } => pending.push(*element),
                Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => {
                    pending.extend(elements);
                }
                Type::Object { properties, .. } => pending.extend(properties.iter().flat_map(Property::types)),
                Type::Utility { args, .. } | Type::Template { parts: args, .. } => pending.extend(args),
                _ => {}
            }
        }
        params
    }

    /// Whether a type holds a utility type waiting for its arguments, those of a generic type included.
    #[must_use]
    pub fn mentions_utility(&self, id: TypeId) -> bool {
        *self.utilities.at(id.0 as usize)
    }

    /// Whether `ty`, whose parts have their numbers, holds a utility type.
    fn holds_utility(&self, ty: &Type) -> bool {
        let holds = |id: &TypeId| *self.utilities.at(id.0 as usize);
        match ty {
            Type::Utility { .. } => true,
            Type::Array { element, .. } => holds(element),
            Type::Template { parts: types, .. }
            | Type::Tuple { elements: types, .. }
            | Type::Union(types)
            | Type::Intersection(types)
            | Type::Instance { args: types, .. } => types.iter().any(holds),
            Type::Object { properties, calls } => {
                properties.iter().flat_map(Property::types).any(|ty| holds(&ty))
                    || calls.iter().any(|call| {
                        holds(&call.ret) || call.this.iter().any(holds) || call.params.iter().any(|p| holds(&p.ty))
                    })
            }
            _ => false,
        }
    }

    /// Adds a generic type with its type parameters; its body comes with [`Self::set_generic_body`].
    ///
    /// # Panics
    ///
    /// With more generic types than `u32::MAX`.
    pub fn new_generic(&mut self, name: &str, params: Vec<u32>) -> u32 {
        let id = u32::try_from(self.generics.len()).expect("fewer generics than u32::MAX");
        self.generics.push(GenericDef { name: name.to_owned(), params, body: well_known::ERROR });
        self.places.derive(Declared::Generic(id), name, (None, &[]));
        id
    }

    /// Records the body of a generic type.
    pub fn set_generic_body(&mut self, generic: u32, body: TypeId) {
        self.generics.at_mut(generic as usize).body = body;
    }

    /// The type parameters of a generic type.
    #[must_use]
    pub fn generic_params(&self, generic: u32) -> Vec<u32> {
        self.generics.at(generic as usize).params.clone()
    }

    /// The name of a generic type.
    #[must_use]
    pub fn generic_name(&self, generic: u32) -> &str {
        &self.generics.at(generic as usize).name
    }

    /// The body of a generic type, its type parameters in place.
    #[must_use]
    pub fn generic_body(&self, generic: u32) -> TypeId {
        self.generics.at(generic as usize).body
    }

    /// `id` with its instances of generic types expanded at the top: the body with the type arguments, which keeps
    /// the instances inside it as they are.
    pub fn expand(&mut self, id: TypeId) -> TypeId {
        let mut current = id;
        // A generic whose body is itself an instance expands again; the bound stops a cycle of aliases.
        for _ in 0..64 {
            let Type::Instance { generic, args } = self.get(current) else { return current };
            let (generic, args) = (*generic, args.clone());
            let def = self.generics.at(generic as usize).clone();
            let map: Vec<(u32, TypeId)> = def.params.iter().copied().zip(args.iter().copied()).collect();
            current = self.substitute(def.body, &map);
            if self.is_unfinished(current, def.body, &map) {
                continue;
            }
            self.record_opened(current, generic, args);
            // The name of an interface, unless the program writes a type with its members as it is.
            let is_named = self.names.contains(&current) || self.written.contains(&current);
            if def.name == OWN_RESULT || (map.is_empty() && is_named) {
                continue;
            }
            if self.names.get(&current).is_none_or(|n| !n.contains('<')) && !matches!(self.get(current), Type::Param(_))
            {
                let shown = self.display(id);
                self.names.insert(current, shown);
            }
        }
        well_known::ERROR
    }

    /// Whether `ty` is `body` with its type parameters still there, which is what a type that meets itself while `map` is
    /// put in it gives. It is no instance of the generic with those types.
    fn is_unfinished(&self, ty: TypeId, body: TypeId, map: &[(u32, TypeId)]) -> bool {
        let is_itself = |param: u32, given: TypeId| matches!(self.get(given), Type::Param(own) if *own == param);
        let changes = |(param, given): &(u32, TypeId)| !is_itself(*param, *given) && self.mentions_any(body, &[*param]);
        ty == body && map.iter().any(changes)
    }

    /// Keeps the instance the object `ty` comes from; two different ones leave it without any.
    fn record_opened(&mut self, ty: TypeId, generic: u32, args: Vec<TypeId>) {
        if args.is_empty() || !matches!(self.get(ty), Type::Object { .. }) {
            return;
        }
        let instance = Some((generic, args));
        let known = self.opened.get(&ty);
        if known == Some(&instance) {
            return;
        }
        let was = known.and_then(|known| known.as_ref().map(|(generic, _)| *generic));
        let now = if known.is_none() { instance } else { None };
        self.note_promise(ty, was.unwrap_or(generic));
        self.opened.insert(ty, now);
    }

    /// Notes that `ty` comes from an instance of `generic` now, or that it does not any more.
    fn note_promise(&mut self, ty: TypeId, generic: u32) {
        self.has_other_promises |= self.promises.contains(&generic) && self.types.is_frozen(ty.0 as usize);
    }

    /// Whether the types that were there when the table was frozen are, or are not, the promises that they were then.
    #[must_use]
    pub fn has_other_promises(&self) -> bool {
        self.has_other_promises
    }

    /// The generic type whose body is `body`.
    pub(crate) fn generic_with_body(&self, body: TypeId) -> Option<u32> {
        let position = self.generics.iter().position(|generic| generic.body == body);
        position.and_then(|generic| u32::try_from(generic).ok())
    }

    /// Makes `id` the type `named`, and gives the object it was. What is known of the types made after it is worked out
    /// again when that of `id` changes, since they may have it among their parts.
    fn give_name(&mut self, id: TypeId, named: Type) -> Type {
        self.params = LayeredMap::default();
        let holds = self.holds_utility(&named);
        let object = std::mem::replace(self.types.at_mut(id.0 as usize), named);
        self.places.keep(id, &object);
        if std::mem::replace(self.utilities.at_mut(id.0 as usize), holds) != holds {
            for later in id.0 as usize + 1..self.types.len() {
                *self.utilities.at_mut(later) = self.holds_utility(self.types.at(later));
            }
        }
        object
    }

    /// Makes the objects that `generic` was expanded to instances of it again, since it has another body.
    pub(crate) fn close_opened(&mut self, generic: u32) {
        let of_it = self.opened.iter().filter_map(|(ty, from)| {
            from.as_ref().filter(|(of, _)| *of == generic).map(|(_, args)| (*ty, args.clone()))
        });
        let of_it: Vec<(TypeId, Vec<TypeId>)> = of_it.collect();
        for (ty, args) in of_it {
            self.note_promise(ty, generic);
            self.opened.remove(&ty);
            let object = self.give_name(ty, Type::Instance { generic, args });
            self.ids.remove(&object);
        }
    }

    /// Gives `generic` the body `body`: the types that had the one before are instances of it.
    pub(crate) fn change_body(&mut self, generic: u32, body: TypeId) {
        let before = self.generic_body(generic);
        let args = self.generic_params(generic).into_iter().map(|param| self.intern(Type::Param(param))).collect();
        self.close_opened(generic);
        if matches!(self.get(before), Type::Object { .. }) {
            let object = self.give_name(before, Type::Instance { generic, args });
            self.ids.remove(&object);
        }
        self.set_generic_body(generic, body);
    }

    /// Makes the body of `generic`, which has no type parameters, the name of the type: that object is what the types
    /// that name it have.
    pub(crate) fn close_body(&mut self, generic: u32) {
        let body = self.generic_body(generic);
        if matches!(self.get(body), Type::Object { .. }) {
            let named = Type::Instance { generic, args: Vec::new() };
            let object = self.give_name(body, named);
            self.ids.remove(&object);
        }
    }

    /// The properties of `ty` when it is an object.
    pub fn object_properties(&mut self, ty: TypeId) -> Option<Vec<Property>> {
        let object = self.expand(ty);
        let Type::Object { properties, .. } = self.get(object) else { return None };
        Some(properties.clone())
    }

    /// Forgets the instances the objects `types` come from.
    pub(crate) fn forget_opened(&mut self, types: &[TypeId]) {
        for ty in types {
            if let Some((generic, _)) = self.opened_from(*ty) {
                self.note_promise(*ty, generic);
            }
            self.opened.remove(ty);
        }
    }

    /// The generic type an expanded object comes from, with its type arguments, when it is only one.
    #[must_use]
    pub(crate) fn opened_from(&self, ty: TypeId) -> Option<(u32, &[TypeId])> {
        self.opened.get(&ty)?.as_ref().map(|(generic, args)| (*generic, args.as_slice()))
    }

    /// The generic type that `ty` is an instance of, with its type arguments, also once it was expanded.
    #[must_use]
    pub fn reference_of(&self, ty: TypeId) -> Option<(u32, Vec<TypeId>)> {
        match self.get(ty) {
            Type::Instance { generic, args } => Some((*generic, args.clone())),
            Type::Object { .. } => self.opened_from(ty).map(|(generic, args)| (generic, args.to_vec())),
            _ => None,
        }
    }

    /// The name of the interface of `generics` that `ty` is of, with its type arguments.
    pub(crate) fn interface_among<'g>(
        &self,
        generics: &'g HashMap<String, u32>,
        ty: TypeId,
    ) -> Option<(&'g str, Vec<TypeId>)> {
        let reference = self.reference_of(ty);
        let is_it = |generic: u32| match &reference {
            Some((of, _)) => *of == generic,
            // An object of an interface without type parameters keeps no reference to it.
            None => self.generic_body(generic) == ty,
        };
        let (name, _) = generics.iter().find(|(_, generic)| is_it(**generic))?;
        Some((name, reference.map(|(_, arguments)| arguments).unwrap_or_default()))
    }

    /// Keeps the type arguments that gave `ty`; two lists that give one type leave it without any.
    fn record_origin(&mut self, ty: TypeId, arguments: Option<Vec<(u32, TypeId)>>) {
        match self.origins.get(&ty) {
            None => self.origins.insert(ty, arguments),
            Some(known) if *known != arguments => self.origins.insert(ty, None),
            Some(_) => {}
        }
    }

    /// The type arguments that gave the expanded type `ty`, when it was made by one list of them alone.
    #[must_use]
    pub fn origin(&self, ty: TypeId) -> Option<&[(u32, TypeId)]> {
        self.origins.get(&ty)?.as_deref()
    }

    /// Whether several lists of type arguments gave the expanded type `ty`.
    #[must_use]
    pub fn has_several_origins(&self, ty: TypeId) -> bool {
        self.origins.get(&ty).is_some_and(Option::is_none)
    }

    /// Records `ty` as what the parameters of `generic` give when each stands for itself.
    pub fn begin_origin(&mut self, generic: u32, ty: TypeId) {
        let params = self.generics.at(generic as usize).params.clone();
        if !params.is_empty() {
            let itself = params.into_iter().map(|param| (param, self.intern(Type::Param(param)))).collect();
            self.record_origin(ty, Some(itself));
        }
    }

    /// Gives `to`, what `from` is with the types of `map`, its own type arguments.
    fn carry_origin(&mut self, from: TypeId, to: TypeId, map: &[(u32, TypeId)]) {
        if from == to {
            return;
        }
        let Some(arguments) = self.origins.get(&from).cloned() else { return };
        let given = arguments.map(|own| own.into_iter().map(|(p, ty)| (p, self.substitute(ty, map))).collect());
        self.record_origin(to, given);
    }

    /// Notes that `to`, what `from` is with the types of `map`, comes from the instance `from` does, with its type
    /// arguments given those types.
    fn carry_opened(&mut self, from: TypeId, to: TypeId, map: &[(u32, TypeId)]) {
        if from == to {
            return;
        }
        let Some((generic, arguments)) = self.opened.get(&from).cloned().flatten() else { return };
        let given = arguments.into_iter().map(|ty| self.substitute(ty, map)).collect();
        self.record_opened(to, generic, given);
    }

    /// Notes that `to`, what `from` is once its utility types are worked out, comes from the instance and from the type
    /// arguments that `from` does, each of them worked out with `work`. A `Promise<URL>` is still a promise then.
    pub(crate) fn carry_worked_out(
        &mut self,
        from: TypeId,
        to: TypeId,
        work: &mut dyn FnMut(&mut Self, TypeId) -> TypeId,
    ) {
        if from == to {
            return;
        }
        if let Some((generic, arguments)) = self.opened.get(&from).cloned().flatten() {
            let given = arguments.into_iter().map(|ty| work(self, ty)).collect();
            self.record_opened(to, generic, given);
        }
        if let Some(arguments) = self.origins.get(&from).cloned() {
            let given = arguments.map(|own| own.into_iter().map(|(param, ty)| (param, work(self, ty))).collect());
            self.record_origin(to, given);
        }
    }

    /// Notes of `to`, what `from` is with the types of `map`, what is known of `from`, while it waits for a type
    /// parameter still.
    fn carry_bounds(&mut self, from: TypeId, to: TypeId, map: &[(u32, TypeId)]) {
        if from == to || self.bounds(to).is_some() || !matches!(self.get(to), Type::Utility { .. }) {
            return;
        }
        // A type parameter with another constraint tells more, or less, than the one it stands for.
        let is_renamed = |(param, ty): &(u32, TypeId)| match self.get(*ty) {
            Type::Param(other) => self.constraint(*other) == self.constraint(*param),
            _ => false,
        };
        let renames = map.iter().filter(|entry| self.mentions_any(from, &[entry.0])).all(is_renamed);
        let (Some(bounds), true) = (self.bounds(from), renames) else { return };
        let [read, write] = [bounds.read, bounds.write].map(|bound| self.substitute(bound, map));
        self.set_bounds(to, crate::indexed_types::Bounds { read, write });
    }

    /// What the alias or the generic type `id` instantiates stands for, one step down.
    pub fn expand_once(&mut self, id: TypeId) -> TypeId {
        let Type::Instance { generic, args } = self.get(id) else { return id };
        let (generic, args) = (*generic, args.clone());
        let def = self.generics.at(generic as usize).clone();
        let map: Vec<(u32, TypeId)> = def.params.iter().copied().zip(args).collect();
        self.substitute(def.body, &map)
    }

    /// Whether the reference `instance` opens into the members that the object type `object` has.
    pub(crate) fn has_members_of(&mut self, object: TypeId, instance: TypeId) -> bool {
        let opened = self.expand(instance);
        let (Type::Object { properties: own, .. }, Type::Object { properties: other, .. }) =
            (self.get(object), self.get(opened))
        else {
            return false;
        };
        !own.is_empty() && own.iter().map(|p| &p.name).eq(other.iter().map(|p| &p.name))
    }

    /// Whether the object type `object` has the members of the reference `list`, with properties named by numbers for its
    /// index signature: `{ length: 1, 0: "a" }` is an `ArrayLike<string>`.
    pub(crate) fn has_elements_of(&mut self, object: TypeId, list: TypeId) -> bool {
        let opened = self.expand(list);
        let (Type::Object { properties: own, .. }, Type::Object { properties: wanted, .. }) =
            (self.get(object), self.get(opened))
        else {
            return false;
        };
        let has = |name: &str| match name {
            NUMBER_INDEX_KEY => own.iter().any(|p| crate::enum_constants::is_number_name(&p.name)),
            name => own.iter().any(|p| p.name == name),
        };
        wanted.iter().any(|p| p.name == NUMBER_INDEX_KEY) && wanted.iter().all(|p| has(&p.name))
    }

    /// Whether the reference `source` opens into an object with each of the members of the reference `wanted`.
    pub(crate) fn has_each_member_of(&mut self, source: TypeId, wanted: TypeId) -> bool {
        let (source, wanted) = (self.expand(source), self.expand(wanted));
        let (Type::Object { properties: own, .. }, Type::Object { properties: wanted, .. }) =
            (self.get(source), self.get(wanted))
        else {
            return false;
        };
        !wanted.is_empty() && wanted.iter().all(|wanted| own.iter().any(|p| p.name == wanted.name))
    }

    /// Records the types of the library that declare the members of arrays and strings.
    pub(crate) fn set_value_types(&mut self, values: ValueTypes) {
        self.values = values;
    }

    /// The type of the member `name` of `source`, an array, a tuple or a string, as the library declares it.
    pub(crate) fn declared_member(&mut self, source: TypeId, name: &str) -> Option<TypeId> {
        let (element, readonly) = match self.get(source).clone() {
            Type::Array { element, readonly } => (element, readonly),
            Type::Tuple { elements, readonly, .. } => (self.union(&elements), readonly),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => {
                let string = self.values.string?;
                return self.member_of(string, name);
            }
            _ => return None,
        };
        let generic = if readonly { self.values.readonly_array } else { self.values.array }?;
        let array = self.intern(Type::Instance { generic, args: vec![element] });
        self.member_of(array, name)
    }

    fn member_of(&mut self, ty: TypeId, name: &str) -> Option<TypeId> {
        let object = self.expand_once(ty);
        let Type::Object { properties, .. } = self.get(object) else { return None };
        properties.iter().find(|property| property.name == name).map(|property| property.ty)
    }

    /// Records which generic is the library's `Iterable`.
    pub fn set_iterable(&mut self, generic: u32) {
        self.iterable = Some(generic);
    }

    /// Whether a generic is the library's `Iterable`.
    #[must_use]
    pub fn is_iterable(&self, generic: u32) -> bool {
        self.iterable == Some(generic)
    }

    /// Records that a generic is the library's `Promise` or its `PromiseLike`.
    pub fn set_promise(&mut self, generic: u32) {
        self.promises.push(generic);
    }

    /// Records that a generic is the library's `IteratorReturnResult`.
    pub fn set_last_step(&mut self, generic: u32) {
        self.last_step = Some(generic);
    }

    /// Whether `ty` is that of the last step of an iterator. Its `value` has the type of what the iterator returns, and it
    /// is `undefined` in a generator that a caller closed or asks once more.
    #[must_use]
    pub fn is_last_step(&self, ty: TypeId) -> bool {
        self.last_step.is_some() && self.opened_from(ty).map(|(generic, _)| generic) == self.last_step
    }

    /// What a promise of the type `ty` is resolved with; none for a type that is no promise of the library.
    #[must_use]
    pub fn promised(&self, ty: TypeId) -> Option<TypeId> {
        let (generic, args) = match self.get(ty) {
            Type::Instance { generic, args } => (*generic, args.as_slice()),
            _ => self.opened_from(ty)?,
        };
        args.first().copied().filter(|_| self.promises.contains(&generic))
    }

    /// Records the static side of class `class` as an object type, for relations.
    pub fn set_class_shape(&mut self, class: u32, shape: TypeId) {
        self.class_shapes.insert(class, shape);
    }

    /// The static side of class `class` as an object type, once the class is built.
    #[must_use]
    pub fn class_shape(&self, class: u32) -> Option<TypeId> {
        self.class_shapes.get(&class).copied()
    }

    /// The type of the `prototype` of a value of type `ty`, when it is a class, with type arguments or without them.
    pub(crate) fn prototype(&self, ty: TypeId) -> Option<TypeId> {
        match self.get(ty) {
            Type::Class(class) => self.class_shape(*class).filter(|shape| *shape != ty).and_then(|s| self.prototype(s)),
            Type::Object { properties, calls } if calls.is_empty() => prototype_of(properties),
            _ => None,
        }
    }

    /// What is known of the indexed access type `id`, if it waits for a type parameter.
    #[must_use]
    pub fn bounds(&self, id: TypeId) -> Option<crate::indexed_types::Bounds> {
        self.bounds.get(&id).copied()
    }

    /// The function type `earlier` with the call signatures of `later` after its own.
    pub fn with_call(&mut self, earlier: TypeId, later: TypeId) -> TypeId {
        let (Type::Object { properties, calls }, Type::Object { calls: more, .. }) =
            (self.get(earlier), self.get(later))
        else {
            return earlier;
        };
        let calls = calls.iter().chain(more).cloned().collect();
        let properties = properties.clone();
        self.intern(Type::Object { properties, calls })
    }

    /// Records the class that `class` extends.
    pub fn set_class_base(&mut self, class: u32, base: Option<u32>) {
        if let Some(base) = base {
            self.class_bases.insert(class, base);
        }
    }

    /// Whether the class whose number has the bits `class` extends `ancestor`.
    #[must_use]
    pub fn derives(&self, class: u64, ancestor: u32) -> bool {
        let mut bases = self.class_bases.iter();
        let first = bases.find(|(id, _)| f64::from(**id).to_bits() == class).map(|(id, _)| *id);
        // A class that extends itself, an error of its own, would go round for ever.
        let chain = std::iter::successors(first, |class| self.class_bases.get(class).copied());
        chain.take(self.class_bases.iter().count() + 1).any(|class| class == ancestor)
    }

    /// Records what is known of the indexed access type `id`.
    pub fn set_bounds(&mut self, id: TypeId, bounds: crate::indexed_types::Bounds) {
        self.bounds.insert(id, bounds);
    }

    /// The type of the function `ty` with the signatures of `other` after its own, each one once: a declaration may be
    /// read more than once.
    pub(crate) fn with_calls_of(&mut self, ty: TypeId, other: TypeId) -> TypeId {
        let calls_of = |types: &Self, ty: TypeId| match types.get(ty) {
            Type::Object { calls, .. } => calls.clone(),
            _ => Vec::new(),
        };
        let mut calls = calls_of(self, ty);
        let added: Vec<Signature> = calls_of(self, other).into_iter().filter(|call| !calls.contains(call)).collect();
        calls.extend(added);
        self.intern(Type::Object { properties: Vec::new(), calls })
    }

    /// The type that type parameter `param` is when nothing gives it one, if its declaration has it.
    #[must_use]
    pub fn type_default(&self, param: u32) -> Option<TypeId> {
        self.defaults.get(&param).copied()
    }

    /// Records the default of type parameter `param`.
    pub fn set_type_default(&mut self, param: u32, default: TypeId) {
        self.defaults.insert(param, default);
    }

    /// Takes the default of type parameter `param` away.
    pub(crate) fn forget_type_default(&mut self, param: u32) {
        self.defaults.remove(&param);
    }

    /// The constraint of type parameter `param`, if it has one.
    #[must_use]
    pub fn constraint(&self, param: u32) -> Option<TypeId> {
        self.constraints.get(&param).copied()
    }

    /// Records the constraint of type parameter `param`.
    pub fn set_constraint(&mut self, param: u32, constraint: TypeId) {
        self.constraints.insert(param, constraint);
    }

    /// `id` with each type parameter of `map` replaced by its type.
    pub fn substitute(&mut self, id: TypeId, map: &[(u32, TypeId)]) -> TypeId {
        if map.is_empty() {
            return id;
        }
        let key = (id, map.to_vec());
        if let Some(done) = self.instances.get(&key) {
            return *done;
        }
        // A recursive type meets itself while it is substituted: it stays as it is there.
        self.instances.insert(key.clone(), id);
        let result = match self.get(id).clone() {
            Type::Param(param) => map.iter().find(|(p, _)| *p == param).map_or(id, |(_, ty)| *ty),
            // A class made inside a generic function has members of the types the call gives.
            Type::Class(class) => self.substituted_class(id, class, map),
            Type::Object { properties, calls } => {
                let properties = properties.into_iter().map(|p| self.substitute_property(p, map)).collect();
                let calls = calls.into_iter().map(|c| self.substitute_signature(&c, map)).collect();
                self.object_like(id, Type::Object { properties, calls })
            }
            Type::Array { element, readonly } => {
                let element = self.substitute(element, map);
                self.intern(Type::Array { element, readonly })
            }
            Type::Tuple { elements, readonly, shape } => {
                let elements = elements.into_iter().map(|e| self.substitute(e, map)).collect();
                let shape = shape.with_ending(|types| self.substitute(types, map));
                self.intern(Type::Tuple { elements, readonly, shape })
            }
            Type::Union(_) => self.substitute_union(id, map),
            Type::Intersection(members) => {
                let members: Vec<TypeId> = members.into_iter().map(|m| self.substitute(m, map)).collect();
                self.intersect(&members)
            }
            Type::Instance { generic, args } => {
                let args = args.into_iter().map(|a| self.substitute(a, map)).collect();
                self.intern(Type::Instance { generic, args })
            }
            Type::Template { texts, parts } => self.substitute_template(&texts, &parts, map),
            Type::Utility { name, args } => {
                let args = args.into_iter().map(|a| self.substitute(a, map)).collect();
                self.intern(Type::Utility { name, args })
            }
            _ => id,
        };
        self.name_instance(id, result, map);
        self.carry_origin(id, result, map);
        self.carry_opened(id, result, map);
        self.instances.insert(key, result);
        self.carry_bounds(id, result, map);
        result
    }

    fn substitute_union(&mut self, id: TypeId, map: &[(u32, TypeId)]) -> TypeId {
        let members = self.members_in_order(id);
        let members: Vec<TypeId> = members.into_iter().map(|m| self.substitute(m, map)).collect();
        self.union_in_order(&members)
    }

    /// Names `result`, what the substitution of `map` made of `id`, after it: `Box<number>`.
    fn name_instance(&mut self, id: TypeId, result: TypeId, map: &[(u32, TypeId)]) {
        if result == id || matches!(self.get(id), Type::Param(_)) {
            return;
        }
        let Some(name) = self.names.get(&id).cloned() else { return };
        let base = name.split('<').next().unwrap_or(&name).to_owned();
        let named = map.iter().filter(|(param, _)| self.mentions_any(id, &[*param]));
        let arguments: Vec<String> = named.map(|(_, ty)| self.display(*ty)).collect();
        self.names.insert(result, format!("{base}<{}>", arguments.join(", ")));
    }

    /// The static side of the class `id` when its members name a parameter of `map`; the class itself otherwise.
    fn substituted_class(&mut self, id: TypeId, class: u32, map: &[(u32, TypeId)]) -> TypeId {
        let params: Vec<u32> = map.iter().map(|(param, _)| *param).collect();
        match self.class_shape(class).filter(|shape| self.mentions_any(*shape, &params)) {
            Some(shape) => self.substitute(shape, map),
            None => id,
        }
    }

    /// The type parameter the program declares that `param` is, or is another name of.
    #[must_use]
    pub fn declared_param(&self, param: u32) -> u32 {
        param.checked_sub(FIRST_RENAMED).map_or(param, |renamed| *self.renamed.at(renamed as usize))
    }

    /// The new names of the type parameters of `signature` that a type of `map` names, since under its own name such a
    /// type would be read as the signature's parameter, and of those whose constraint or default `map` changes.
    fn renamings(&mut self, signature: &Signature, map: &[(u32, TypeId)]) -> Substitution {
        let replaced: Vec<u32> = map.iter().map(|(param, _)| *param).collect();
        let changes = |p: u32| {
            let declared = self.constraint(p).into_iter().chain(self.type_default(p));
            declared.into_iter().any(|ty| self.mentions_any(ty, &replaced))
        };
        let captured: Vec<u32> = signature
            .type_params
            .iter()
            .copied()
            .filter(|p| changes(*p) || map.iter().any(|(_, ty)| self.mentions_any(*ty, &[*p])))
            .collect();
        let mut renamings = Vec::new();
        for param in captured {
            let key = (param, map.to_vec());
            let known = self.renamings.get(&key).copied();
            let given: Vec<TypeId> = map.iter().map(|(_, ty)| *ty).collect();
            let fresh = known.unwrap_or_else(|| self.renamed_param(param, &given));
            self.renamings.insert(key, fresh);
            let ty = self.intern(Type::Param(fresh));
            renamings.push((param, ty));
            if known.is_some() {
                continue;
            }
            let whole: Substitution = map.iter().chain(&renamings).copied().collect();
            if let Some(constraint) = self.constraint(param) {
                let constraint = self.substitute(constraint, &whole);
                self.set_constraint(fresh, constraint);
            }
            if let Some(default) = self.type_default(param) {
                let default = self.substitute(default, &whole);
                self.set_type_default(fresh, default);
            }
        }
        renamings
    }

    /// `param` as if it had no constraint: always the same type for the same parameter.
    pub(crate) fn bare_param(&mut self, param: u32) -> TypeId {
        let key = (param, Vec::new());
        let known = self.renamings.get(&key).copied();
        let bare = known.unwrap_or_else(|| self.renamed_param(param, &[]));
        self.renamings.insert(key, bare);
        self.intern(Type::Param(bare))
    }

    /// Another type parameter with the declaration of `param`, for a substitution that gives the types `given`.
    pub(crate) fn renamed_param(&mut self, param: u32, given: &[TypeId]) -> u32 {
        let fresh = FIRST_RENAMED + u32::try_from(self.renamed.len()).expect("fewer type parameters than u32::MAX");
        self.renamed.push(self.declared_param(param));
        self.places.derive(Declared::Param(fresh), "", (Some(Declared::Param(param)), given));
        let (named, ty) = (self.intern(Type::Param(param)), self.intern(Type::Param(fresh)));
        if let Some(name) = self.names.get(&named).cloned() {
            self.names.insert(ty, name);
        }
        if let Some(default) = self.type_default(param) {
            self.set_type_default(fresh, default);
        }
        fresh
    }

    /// A signature with the type parameters of `map` replaced; its own type parameters stay, under another name when a
    /// type of `map` has the one of theirs.
    pub fn substitute_signature(&mut self, signature: &Signature, map: &[(u32, TypeId)]) -> Signature {
        let mut own: Substitution = map.iter().copied().filter(|(p, _)| !signature.type_params.contains(p)).collect();
        let renamings = if signature.type_params.is_empty() { Vec::new() } else { self.renamings(signature, &own) };
        let type_params = signature
            .type_params
            .iter()
            .map(|p| match renamings.iter().find(|(from, _)| from == p).map(|(_, ty)| self.get(*ty)) {
                Some(Type::Param(fresh)) => *fresh,
                _ => *p,
            })
            .collect();
        own.extend(renamings);
        let params =
            signature.params.iter().map(|p| Parameter { ty: self.substitute(p.ty, &own), ..p.clone() }).collect();
        let ret = self.substitute(signature.ret, &own);
        let predicate = signature.predicate.map(|p| Predicate { ty: p.ty.map(|ty| self.substitute(ty, &own)), ..p });
        let this = signature.this.map(|ty| self.substitute(ty, &own));
        let (method, is_fresh) = (signature.method, signature.is_fresh);
        Signature { params, ret, type_params, predicate, method, this, is_fresh }
    }

    /// The name an interface or an alias gives the type, if one does.
    #[must_use]
    pub fn name(&self, id: TypeId) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Whether messages write a type by the name a declaration gives it: `number`, a literal and the member of an enum
    /// are written as they are.
    #[must_use]
    pub fn takes_name(&self, id: TypeId) -> bool {
        let ty = self.get(id);
        let literal = matches!(
            ty,
            Type::BooleanLiteral(_) | Type::NumberLiteral(_) | Type::BigIntLiteral(_) | Type::StringLiteral(_)
        );
        !literal && !matches!(ty, Type::EnumMember { .. }) && keyword_name(ty).is_none()
    }

    /// Records the name an interface or an alias gives a type; a later name replaces an earlier one.
    pub fn set_name(&mut self, id: TypeId, name: &str) {
        self.library_named.remove(&id);
        self.names.insert(id, name.to_owned());
    }

    /// Records the name that a declaration of the library gives a type, unless the program writes that type as it is: an
    /// interface of the library with the same members would show in the messages about `{ name: string }`.
    pub(crate) fn set_library_name(&mut self, id: TypeId, name: &str) {
        if !self.written.contains(&id) {
            self.set_name(id, name);
            self.library_named.insert(id, ());
        }
    }

    /// Whether `id` is `{}`.
    pub(crate) fn is_empty_object(&self, id: TypeId) -> bool {
        matches!(self.get(id), Type::Object { properties, calls } if properties.is_empty() && calls.is_empty())
    }

    /// Records that the program writes the object type `id` as it is.
    pub(crate) fn set_written(&mut self, id: TypeId) {
        self.written.insert(id, ());
        if self.library_named.remove(&id) {
            self.names.remove(&id);
        }
    }

    /// The text the official compiler writes for `id` in a message.
    #[must_use]
    pub fn display(&self, id: TypeId) -> String {
        self.display_at(id, 0)
    }

    /// The text of `id` at `depth` levels inside another type; past [`DISPLAY_DEPTH`] it is `...`, as the official
    /// compiler cuts a recursive type it writes out.
    /// A utility type waiting for its arguments, as written: `keyof T`, `NonNullable<T>`.
    fn display_utility(&self, name: &str, args: &[TypeId], depth: usize) -> String {
        if let (crate::indexed_types::INDEXED, [object, index]) = (name, args) {
            return format!("{}[{}]", self.display_operand(*object, depth), self.display_at(*index, depth));
        }
        if let Some(kinds) = crate::spread_tuples::spread_kinds(name) {
            let shown: Vec<String> =
                kinds.iter().zip(args).map(|(kind, ty)| kind.written(&self.display_operand(*ty, depth))).collect();
            return format!("[{}]", shown.join(", "));
        }
        if name == "keyof" {
            let shown: Vec<String> = args.iter().map(|a| self.display_operand(*a, depth)).collect();
            return format!("keyof {}", shown.join(", "));
        }
        let shown: Vec<String> = args.iter().map(|a| self.display_at(*a, depth)).collect();
        format!("{name}<{}>", shown.join(", "))
    }

    fn display_at(&self, id: TypeId, depth: usize) -> String {
        if depth > DISPLAY_DEPTH {
            return "...".to_owned();
        }
        let next = depth + 1;
        match self.get(id) {
            Type::BooleanLiteral(value) => value.to_string(),
            Type::NumberLiteral(bits) => crate::number_text(f64::from_bits(*bits)),
            Type::BigIntLiteral(digits) => format!("{digits}n"),
            Type::StringLiteral(text) => crate::quoted(text),
            Type::Template { texts, parts } => self.display_template(texts, parts),
            Type::Utility { name, .. } if crate::waiting_places::waits_at_place(name) => {
                self.names.get(&id).cloned().unwrap_or_else(|| "...".to_owned())
            }
            Type::Utility { name, args } => self.display_utility(name, args, next),
            // An interface, an alias or a class is written by its name, as the official compiler writes it.
            Type::Object { properties, calls } => {
                self.names.get(&id).cloned().unwrap_or_else(|| self.display_object(properties, calls, next))
            }
            Type::Class(_) => self.names.get(&id).cloned().unwrap_or_else(|| "typeof class".to_owned()),
            Type::Param(_) => self.names.get(&id).cloned().unwrap_or_else(|| "T".to_owned()),
            Type::EnumMember { name, .. } => self.names.get(&id).cloned().unwrap_or_else(|| name.clone()),
            Type::Instance { generic, args } => self.display_instance(*generic, args, next),
            Type::Array { element, readonly } => {
                let prefix = if *readonly { "readonly " } else { "" };
                format!("{prefix}{}[]", self.display_operand(*element, next))
            }
            Type::Tuple { elements, readonly, shape } => {
                let prefix = if *readonly { "readonly " } else { "" };
                let inner: Vec<String> =
                    (0..elements.len()).map(|i| self.display_element(elements, *shape, i, next)).collect();
                format!("{prefix}[{}]", inner.join(", "))
            }
            Type::Union(_) | Type::Intersection(_) if self.names.contains(&id) => {
                self.names.get(&id).cloned().unwrap_or_default()
            }
            Type::Union(members) => {
                let ordered = self.in_display_order(members);
                let inner: Vec<String> = ordered.into_iter().map(|m| self.display_member(m, next)).collect();
                inner.join(" | ")
            }
            Type::Intersection(members) => {
                let inner: Vec<String> = members.iter().map(|m| self.display_operand(*m, next)).collect();
                inner.join(" & ")
            }
            // The rest are named by their keyword.
            other => keyword_name(other).unwrap_or_default().to_owned(),
        }
    }

    fn display_instance(&self, generic: u32, args: &[TypeId], depth: usize) -> String {
        let name = &self.generics.at(generic as usize).name;
        if args.is_empty() {
            return name.clone();
        }
        let shown: Vec<String> = args.iter().map(|arg| self.display_at(*arg, depth)).collect();
        format!("{name}<{}>", shown.join(", "))
    }

    /// Where a member goes when a union is written out, as the official compiler (7.0) orders it: by kind (`void`,
    /// `string`, `number`, `bigint`, string literals, number literals, `bigint` literals, booleans, enum members,
    /// type parameters, named object types, anonymous ones), then by value or by name, then in the order the types were made.
    fn display_key(&self, id: TypeId) -> DisplayKey {
        let named = |rank: u8, name: String| DisplayKey { rank, value: 0, name, id };
        match self.get(id) {
            Type::Error | Type::Unknown => named(0, String::new()),
            Type::Void => named(1, String::new()),
            Type::String => named(2, String::new()),
            Type::Number => named(3, String::new()),
            Type::Native(native) => named(3, native.name().to_owned()),
            Type::BigInt => named(4, String::new()),
            Type::Symbol => named(4, "symbol".to_owned()),
            Type::StringLiteral(text) => named(5, text.clone()),
            Type::Template { .. } => named(5, self.display_at(id, 1)),
            Type::NumberLiteral(bits) => DisplayKey { rank: 6, value: ordered_bits(*bits), name: String::new(), id },
            Type::BigIntLiteral(_) => named(7, String::new()),
            Type::Boolean | Type::BooleanLiteral(false) => named(8, String::new()),
            Type::BooleanLiteral(true) => DisplayKey { rank: 8, value: 1, name: String::new(), id },
            Type::EnumMember { .. } => named(9, self.display_at(id, 1)),
            Type::Never => named(10, String::new()),
            Type::Param(_) | Type::Utility { .. } | Type::Intersection(_) => named(11, self.display_at(id, 1)),
            Type::Array { readonly, .. } => named(12, if *readonly { "ReadonlyArray" } else { "Array" }.to_owned()),
            Type::Instance { .. } | Type::Class(_) | Type::Object { .. } | Type::Tuple { .. } | Type::Union(_) => {
                match self.names.get(&id) {
                    Some(name) => named(12, name.trim_start_matches("typeof ").to_owned()),
                    None if matches!(self.get(id), Type::Instance { .. }) => named(12, self.display_at(id, 1)),
                    None => named(13, String::new()),
                }
            }
            Type::NonPrimitive => named(10, "object".to_owned()),
            Type::Undefined | Type::Null => named(14, String::new()),
        }
    }

    /// The element of an array, in parentheses when `[]` would read only its end.
    fn display_operand(&self, id: TypeId, depth: usize) -> String {
        let shown = self.display_member(id, depth);
        let open = match self.get(id) {
            Type::Union(_) | Type::Intersection(_) => !self.names.contains(&id),
            Type::Class(_) | Type::Array { readonly: true, .. } | Type::Tuple { readonly: true, .. } => true,
            _ => false,
        };
        if open { format!("({shown})") } else { shown }
    }

    /// The members of a union in the order in which the official compiler writes them: the one of `display_key`, with
    /// `null` and `undefined` last, as in `string | number | boolean | null | undefined`.
    #[must_use]
    pub fn in_display_order(&self, members: &[TypeId]) -> Vec<TypeId> {
        let nullish = [well_known::NULL, well_known::UNDEFINED];
        let mut first: Vec<(DisplayKey, TypeId)> =
            members.iter().filter(|m| !nullish.contains(m)).map(|m| (self.display_key(*m), *m)).collect();
        first.sort_by(|(a, _), (b, _)| a.cmp(b));
        let last = nullish.into_iter().filter(|n| members.contains(n));
        first.into_iter().map(|(_, m)| m).chain(last).collect()
    }

    /// A member of a union: a function type is written in parentheses.
    fn display_member(&self, id: TypeId, depth: usize) -> String {
        let shown = self.display_at(id, depth);
        let is_function = matches!(self.get(id), Type::Object { properties, calls }
            if !self.names.contains(&id) && properties.len() + calls.len() == 1
                && properties.iter().all(|p| is_construct_key(&p.name)));
        if is_function { format!("({shown})") } else { shown }
    }

    fn display_object(&self, properties: &[Property], calls: &[Signature], depth: usize) -> String {
        let next = depth;
        if properties.is_empty() && calls.len() == 1 {
            return self.display_signature(&calls[0], " => ", next);
        }
        // A construct signature is written as the official compiler writes it: `new (s: string) => T`.
        let constructs: Vec<&Signature> = properties
            .iter()
            .filter(|p| is_construct_key(&p.name))
            .flat_map(|p| match self.get(p.ty) {
                Type::Object { calls, .. } => calls.iter().collect(),
                _ => Vec::new(),
            })
            .collect();
        if calls.is_empty() && properties.len() == 1 && constructs.len() == 1 {
            let modifier = if properties[0].name == ABSTRACT_CONSTRUCT_KEY { "abstract " } else { "" };
            return format!("{modifier}new {}", self.display_signature(constructs[0], " => ", next));
        }
        let mut parts: Vec<String> = calls.iter().map(|c| self.display_signature(c, ": ", next)).collect();
        parts.extend(constructs.iter().map(|c| format!("new {}", self.display_signature(c, ": ", next))));
        let mut indexes: Vec<_> = properties.iter().filter_map(|p| Some((Self::index_type(&p.name)?, p.ty))).collect();
        indexes.sort_unstable();
        parts.extend(
            indexes
                .into_iter()
                .map(|(key, ty)| format!("[key: {}]: {}", self.display_at(key, next), self.display_at(ty, next))),
        );
        for p in properties.iter().filter(|p| !is_signature_key(&p.name)) {
            let readonly = if p.readonly { "readonly " } else { "" };
            let optional = if p.optional { "?" } else { "" };
            let name = crate::shown_texts::property_name(&p.name);
            parts.push(format!("{readonly}{name}{optional}: {}", self.display_at(p.ty, next)));
        }
        if parts.is_empty() { "{}".to_owned() } else { format!("{{ {}; }}", parts.join("; ")) }
    }

    /// An element of a tuple: `T`, `T?` without the `undefined` that says that it may be left out, or `...T[]`.
    fn display_element(&self, elements: &[TypeId], shape: TupleShape, index: usize, depth: usize) -> String {
        let least = shape.required(elements.len());
        let ty = elements[index];
        if shape.rest && index + 1 == elements.len() {
            let ending = self.ending(shape);
            let (rest, after) = ending.split_first().map_or((ty, &[][..]), |(rest, after)| (*rest, after));
            let rest = format!("...{}[]", self.display_operand(rest, depth));
            let after = after.iter().map(|ty| self.display_at(*ty, depth));
            return std::iter::once(rest).chain(after).collect::<Vec<_>>().join(", ");
        }
        if index < least {
            return self.display_at(ty, depth);
        }
        let members: Vec<TypeId> = self.members(ty).into_iter().filter(|m| *m != well_known::UNDEFINED).collect();
        match members.as_slice() {
            [] => format!("{}?", self.display_at(ty, depth)),
            [only] => format!("{}?", self.display_operand(*only, depth)),
            [well_known::FALSE, well_known::TRUE] | [well_known::TRUE, well_known::FALSE] => "boolean?".to_owned(),
            _ => {
                let mut shown: Vec<(DisplayKey, String)> =
                    members.iter().map(|m| (self.display_key(*m), self.display_at(*m, depth))).collect();
                shown.sort_by(|(a, _), (b, _)| a.cmp(b));
                let shown: Vec<String> = shown.into_iter().map(|(_, text)| text).collect();
                format!("({})?", shown.join(" | "))
            }
        }
    }

    fn display_signature(&self, sig: &Signature, arrow: &str, depth: usize) -> String {
        let next = depth;
        let this = sig.this.map(|ty| format!("this: {}", self.display_at(ty, next)));
        let params: Vec<String> = this
            .into_iter()
            .chain(sig.params.iter().map(|p| {
                let rest = if p.rest { "..." } else { "" };
                let optional = if p.optional { "?" } else { "" };
                format!("{rest}{}{optional}: {}", p.name, self.display_at(p.ty, next))
            }))
            .collect();
        let ret = match &sig.predicate {
            Some(predicate) => self.display_predicate(sig, predicate, next),
            None => self.display_at(sig.ret, next),
        };
        format!("{}({}){arrow}{ret}", self.display_type_params(&sig.type_params, next), params.join(", "))
    }

    /// The type parameters of a generic signature: `<T, K extends string>`.
    fn display_type_params(&self, params: &[u32], depth: usize) -> String {
        if params.is_empty() {
            return String::new();
        }
        let shown: Vec<String> = params
            .iter()
            .map(|param| {
                let id = self.ids.get(&Type::Param(*param));
                let name = id.map_or_else(|| "T".to_owned(), |id| self.display_at(*id, depth));
                match self.constraint(*param) {
                    Some(constraint) => format!("{name} extends {}", self.display_at(constraint, depth)),
                    None => name,
                }
            })
            .collect();
        format!("<{}>", shown.join(", "))
    }

    /// What a signature with a type predicate returns: `value is string`, `asserts this`.
    fn display_predicate(&self, sig: &Signature, predicate: &Predicate, depth: usize) -> String {
        let target = match predicate.target {
            PredicateTarget::This => "this",
            PredicateTarget::Param(at) => sig.params.get(at).map_or("", |param| param.name.as_str()),
        };
        let asserts = if predicate.asserts { "asserts " } else { "" };
        let is = predicate.ty.map_or_else(String::new, |ty| format!(" is {}", self.display_at(ty, depth)));
        format!("{asserts}{target}{is}")
    }

    /// The text of a call signature: `(name: string) => void`.
    pub(crate) fn display_call(&self, sig: &Signature) -> String {
        self.display_signature(sig, " => ", 0)
    }
}

/// The order of a union's member when it is written out: see `Interner::display_key`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct DisplayKey {
    rank: u8,
    value: u64,
    name: String,
    id: TypeId,
}

/// The bits of a number, mapped so that their order as integers is the order of the numbers.
pub(crate) fn ordered_bits(bits: u64) -> u64 {
    if bits >> 63 == 1 { !bits } else { bits | (1 << 63) }
}

/// How a type named by a keyword is written: `string`, `void`; the error type as `any`, as the official compiler does.
fn keyword_name(ty: &Type) -> Option<&'static str> {
    Some(match ty {
        Type::Error => "any",
        Type::Unknown => "unknown",
        Type::Never => "never",
        Type::Void => "void",
        Type::Undefined => "undefined",
        Type::Null => "null",
        Type::Boolean => "boolean",
        Type::Number => "number",
        Type::Native(native) => native.name(),
        Type::String => "string",
        Type::BigInt => "bigint",
        Type::Symbol => "symbol",
        Type::NonPrimitive => "object",
        _ => return None,
    })
}
