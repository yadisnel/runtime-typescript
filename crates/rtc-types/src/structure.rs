//! A name for a type that says what it is made of. Two modules that make the same type on their own give
//! it the same name, whatever its number is in each of them. What the program declares goes by the module and the place
//! that declare it, as in the order of the types.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::intern::{Access, Interner, Property, Signature, Type, TypeId};
use crate::tuples::TupleShape;
use crate::type_order::{Declared, Origin, rank};

/// How many bytes of the hash the name has.
const NAME_BYTES: usize = 8;

/// What a type being read stands for inside itself.
const OPEN: Digest = [0; 32];

type Digest = [u8; 32];

impl Interner {
    /// The name of what `id` is made of, in hexadecimal.
    #[must_use]
    pub fn structure_name(&self, id: TypeId) -> String {
        let digest = Reading { types: self, known: HashMap::new(), declared: HashMap::new() }.ty(id);
        digest[..NAME_BYTES].iter().fold(String::new(), |mut name, byte| {
            let _ = write!(name, "{byte:02x}");
            name
        })
    }
}

struct Reading<'t> {
    types: &'t Interner,
    known: HashMap<TypeId, Digest>,
    declared: HashMap<Declared, Digest>,
}

/// The parts of a type, each with its length before it.
#[derive(Default)]
struct Parts(Vec<u8>);

impl Parts {
    fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        self.0.extend_from_slice(bytes);
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn number(&mut self, number: u64) {
        self.0.extend_from_slice(&number.to_le_bytes());
    }

    fn count(&mut self, count: usize) {
        self.number(count as u64);
    }

    fn flags(&mut self, flags: &[bool]) {
        self.0.extend(flags.iter().map(|flag| u8::from(*flag)));
    }

    fn digest(&mut self, digest: Digest) {
        self.0.extend_from_slice(&digest);
    }
}

impl Reading<'_> {
    fn ty(&mut self, id: TypeId) -> Digest {
        if let Some(known) = self.known.get(&id) {
            return *known;
        }
        self.known.insert(id, OPEN);
        let types = self.types;
        let ty = types.made(id);
        let mut parts = Parts(vec![rank(ty)]);
        self.parts(ty, &mut parts);
        let digest = rt_blake3::hash(&parts.0);
        self.known.insert(id, digest);
        digest
    }

    fn list(&mut self, ids: &[TypeId], parts: &mut Parts) {
        parts.count(ids.len());
        for id in ids {
            let digest = self.ty(*id);
            parts.digest(digest);
        }
    }

    fn parts(&mut self, ty: &Type, parts: &mut Parts) {
        match ty {
            Type::Native(native) => parts.text(native.name()),
            Type::BooleanLiteral(value) => parts.flags(&[*value]),
            Type::NumberLiteral(bits) => parts.number(*bits),
            Type::BigIntLiteral(text) | Type::StringLiteral(text) => parts.text(text),
            Type::Template { texts, parts: inside } => {
                for text in texts {
                    parts.text(text);
                }
                self.list(inside, parts);
            }
            Type::Array { element, readonly } => {
                parts.flags(&[*readonly]);
                self.list(&[*element], parts);
            }
            Type::Tuple { elements, readonly, shape } => {
                parts.flags(&[*readonly, shape.rest]);
                self.tuple(elements, shape, parts);
            }
            Type::Union(members) | Type::Intersection(members) => self.list(members, parts),
            Type::EnumMember { enum_id, name, value } => {
                self.declared(Declared::Enum(*enum_id), parts);
                parts.text(name);
                self.list(&[*value], parts);
            }
            Type::Param(param) => self.declared(Declared::Param(*param), parts),
            Type::Class(class) => self.declared(Declared::Class(*class), parts),
            Type::Instance { generic, args } => {
                self.declared(Declared::Generic(*generic), parts);
                self.list(args, parts);
            }
            Type::Utility { name, args } => {
                parts.text(name);
                self.list(args, parts);
            }
            Type::Object { properties, calls } => self.object(properties, calls, parts),
            // The rest are what their kind says.
            Type::Error
            | Type::Unknown
            | Type::Never
            | Type::Void
            | Type::Undefined
            | Type::Null
            | Type::Boolean
            | Type::Number
            | Type::String
            | Type::BigInt
            | Type::Symbol
            | Type::NonPrimitive => {}
        }
    }

    fn tuple(&mut self, elements: &[TypeId], shape: &TupleShape, parts: &mut Parts) {
        parts.count(shape.optional);
        self.list(elements, parts);
        parts.count(shape.ending.map_or(0, |ending| ending.count));
        let after: Vec<TypeId> = shape.ending.iter().map(|ending| ending.types).collect();
        self.list(&after, parts);
    }

    fn object(&mut self, properties: &[Property], calls: &[Signature], parts: &mut Parts) {
        parts.count(properties.len());
        for property in properties {
            self.property(property, parts);
        }
        parts.count(calls.len());
        for call in calls {
            self.signature(call, parts);
        }
    }

    fn property(&mut self, property: &Property, parts: &mut Parts) {
        parts.text(&property.name);
        parts.flags(&[property.optional, property.readonly, property.setter.is_some()]);
        parts.number(property.place as u64);
        self.access(property.access, parts);
        self.list(&[property.ty], parts);
        parts.flags(&[property.key.is_some()]);
        if let Some(key) = property.key {
            self.list(&[key], parts);
        }
        if let Some(setter) = property.setter {
            self.access(setter.access, parts);
            self.list(&[setter.ty], parts);
        }
    }

    fn access(&mut self, access: Access, parts: &mut Parts) {
        let (kind, class) = match access {
            Access::Public => (0, None),
            Access::Protected(class) => (1, Some(class)),
            Access::Private(class) => (2, Some(class)),
        };
        parts.number(kind);
        if let Some(class) = class {
            self.declared(Declared::Class(class), parts);
        }
    }

    fn signature(&mut self, call: &Signature, parts: &mut Parts) {
        parts.flags(&[call.method, call.this.is_some(), call.predicate.is_some()]);
        parts.count(call.params.len());
        for param in &call.params {
            parts.flags(&[param.optional, param.rest]);
            self.list(&[param.ty], parts);
        }
        parts.count(call.type_params.len());
        for param in &call.type_params {
            self.declared(Declared::Param(*param), parts);
        }
        let told = call.predicate.as_ref().and_then(|predicate| predicate.ty);
        self.list(&[call.ret].into_iter().chain(call.this).chain(told).collect::<Vec<_>>(), parts);
    }

    fn declared(&mut self, declared: Declared, parts: &mut Parts) {
        if let Some(known) = self.declared.get(&declared) {
            parts.digest(*known);
            return;
        }
        self.declared.insert(declared, OPEN);
        let mut own = Parts::default();
        match self.types.places.origin(declared) {
            Some(Origin::Written(module, at, name)) => {
                own.text(module);
                own.number(u64::from(*at));
                own.text(name);
            }
            Some(Origin::Made(name, source, made_of)) => {
                own.text(name);
                if let Some(source) = source {
                    self.declared(*source, &mut own);
                }
                self.list(made_of, &mut own);
            }
            None => own.text(&format!("{declared:?}")),
        }
        let digest = rt_blake3::hash(&own.0);
        self.declared.insert(declared, digest);
        parts.digest(digest);
    }
}
