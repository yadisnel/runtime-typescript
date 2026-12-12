//! Interned types (007 T004): each distinct type is stored once and named by a [`TypeId`], so equal types compare by
//! their ids and the relation cache can key on them.

use std::collections::HashMap;

/// An interned type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(u32);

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
}

impl Property {
    /// A public property, neither optional nor readonly.
    #[must_use]
    pub fn new(name: impl Into<String>, ty: TypeId) -> Self {
        Self { name: name.into(), ty, optional: false, readonly: false, access: Access::Public }
    }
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

/// A call signature.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    /// The parameters, in order.
    pub params: Vec<Parameter>,
    /// The return type.
    pub ret: TypeId,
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
    /// `string`.
    String,
    /// `bigint`.
    BigInt,
    /// A boolean literal type.
    BooleanLiteral(bool),
    /// A number literal type, by the bits of its value.
    NumberLiteral(u64),
    /// A string literal type.
    StringLiteral(String),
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
    },
    /// A union of two or more members, sorted by id, none of them a union.
    Union(Vec<TypeId>),
    /// The value of a class, its static side: the class's index in the checker's table of classes, which holds its
    /// construct signature, its statics and its instance type.
    Class(u32),
}

/// The table of interned types.
#[derive(Debug)]
pub struct Interner {
    types: Vec<Type>,
    ids: HashMap<Type, TypeId>,
    names: HashMap<TypeId, String>,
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
}

impl Default for Interner {
    fn default() -> Self {
        let mut interner = Interner { types: Vec::new(), ids: HashMap::new(), names: HashMap::new() };
        for ty in [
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
        ] {
            interner.intern(ty);
        }
        interner
    }
}

impl Interner {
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
        self.types.push(ty.clone());
        self.ids.insert(ty, id);
        id
    }

    /// The type of `id`.
    #[must_use]
    pub fn get(&self, id: TypeId) -> &Type {
        &self.types[id.0 as usize]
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
        if flat.contains(&well_known::TRUE) && flat.contains(&well_known::FALSE) {
            flat.push(well_known::BOOLEAN);
        }
        let has = |flat: &[TypeId], id| flat.contains(&id);
        let mut kept: Vec<TypeId> = flat
            .iter()
            .copied()
            .filter(|id| match self.get(*id) {
                Type::BooleanLiteral(_) => !has(&flat, well_known::BOOLEAN),
                Type::NumberLiteral(_) => !has(&flat, well_known::NUMBER),
                Type::StringLiteral(_) => !has(&flat, well_known::STRING),
                _ => true,
            })
            .collect();
        kept.sort_unstable();
        kept.dedup();
        match kept.len() {
            0 => well_known::NEVER,
            1 => kept[0],
            _ => self.intern(Type::Union(kept)),
        }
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
                Type::StringLiteral(_) => well_known::STRING,
                _ => member,
            })
            .collect();
        self.union(&widened)
    }

    /// `id` without `undefined`.
    pub fn without_undefined(&mut self, id: TypeId) -> TypeId {
        let kept: Vec<TypeId> = self.members(id).into_iter().filter(|m| *m != well_known::UNDEFINED).collect();
        self.union(&kept)
    }

    /// The name an interface or an alias gives the type, if one does.
    #[must_use]
    pub fn name(&self, id: TypeId) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    /// Records the name an interface or an alias gives a type; a later name replaces an earlier one.
    pub fn set_name(&mut self, id: TypeId, name: &str) {
        self.names.insert(id, name.to_owned());
    }

    /// The text the official compiler writes for `id` in a message.
    #[must_use]
    pub fn display(&self, id: TypeId) -> String {
        match self.get(id) {
            Type::Error => "error".to_owned(),
            Type::Unknown => "unknown".to_owned(),
            Type::Never => "never".to_owned(),
            Type::Void => "void".to_owned(),
            Type::Undefined => "undefined".to_owned(),
            Type::Null => "null".to_owned(),
            Type::Boolean => "boolean".to_owned(),
            Type::Number => "number".to_owned(),
            Type::String => "string".to_owned(),
            Type::BigInt => "bigint".to_owned(),
            Type::BooleanLiteral(value) => value.to_string(),
            Type::NumberLiteral(bits) => f64::from_bits(*bits).to_string(),
            Type::StringLiteral(text) => format!("\"{text}\""),
            // An interface, an alias or a class is written by its name, as the official compiler writes it.
            Type::Object { properties, calls } => {
                self.names.get(&id).cloned().unwrap_or_else(|| self.display_object(properties, calls))
            }
            Type::Class(_) => self.names.get(&id).cloned().unwrap_or_else(|| "typeof class".to_owned()),
            Type::Array { element, readonly } => {
                let prefix = if *readonly { "readonly " } else { "" };
                format!("{prefix}{}[]", self.display_operand(*element))
            }
            Type::Tuple { elements, readonly } => {
                let prefix = if *readonly { "readonly " } else { "" };
                let inner: Vec<String> = elements.iter().map(|e| self.display(*e)).collect();
                format!("{prefix}[{}]", inner.join(", "))
            }
            Type::Union(members) => {
                // The official compiler writes `null` and `undefined` last: `string | null | undefined`.
                let nullish = [well_known::NULL, well_known::UNDEFINED];
                let first = members.iter().filter(|m| !nullish.contains(m));
                let last = nullish.iter().filter(|n| members.contains(n));
                let inner: Vec<String> = first.chain(last).map(|m| self.display(*m)).collect();
                inner.join(" | ")
            }
        }
    }

    fn display_operand(&self, id: TypeId) -> String {
        match self.get(id) {
            Type::Union(_) => format!("({})", self.display(id)),
            _ => self.display(id),
        }
    }

    fn display_object(&self, properties: &[Property], calls: &[Signature]) -> String {
        if properties.is_empty() && calls.len() == 1 {
            return self.display_signature(&calls[0], " => ");
        }
        let mut parts: Vec<String> = calls.iter().map(|c| self.display_signature(c, ": ")).collect();
        for p in properties {
            let readonly = if p.readonly { "readonly " } else { "" };
            let optional = if p.optional { "?" } else { "" };
            parts.push(format!("{readonly}{}{optional}: {}", p.name, self.display(p.ty)));
        }
        if parts.is_empty() { "{}".to_owned() } else { format!("{{ {}; }}", parts.join("; ")) }
    }

    fn display_signature(&self, sig: &Signature, arrow: &str) -> String {
        let params: Vec<String> = sig
            .params
            .iter()
            .map(|p| {
                let rest = if p.rest { "..." } else { "" };
                let optional = if p.optional { "?" } else { "" };
                format!("{rest}{}{optional}: {}", p.name, self.display(p.ty))
            })
            .collect();
        format!("({}){arrow}{}", params.join(", "), self.display(sig.ret))
    }
}
