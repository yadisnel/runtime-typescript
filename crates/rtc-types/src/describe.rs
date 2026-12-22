//! The structure of the types a value or a type leads to (007 FR-009). A type is written by its name, so the text of
//! `(options: Options) => void` stays the same when a property of `Options` changes; here is each named type it leads
//! to with its members.

use std::collections::HashSet;

use crate::intern::is_signature_key;
use crate::intern::{Access, Interner, Property, Type, TypeId, is_construct_key};
use crate::ir::Program;

/// A named type with what it is made of.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shape {
    /// Its name as the official compiler writes it.
    pub name: String,
    /// Whether it is the instance or the static side of a class, which only the class makes.
    pub class: bool,
    /// Its members, sorted; those of a type that is no object have no name.
    pub members: Vec<Member>,
}

/// A member of a named type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Member {
    /// Its name; `()` for a call signature, `new` for a construct signature, empty for a member of a union.
    pub name: String,
    /// Its type.
    pub ty: String,
    /// Whether it is optional.
    pub optional: bool,
    /// Whether it is readonly.
    pub readonly: bool,
    /// Whether only its class, or its class and its subclasses, may read it.
    pub hidden: bool,
}

impl Member {
    fn plain(name: &str, ty: String) -> Self {
        Self { name: name.to_owned(), ty, optional: false, readonly: false, hidden: false }
    }
}

/// The named types that `roots` lead to, sorted and each once.
#[must_use]
pub fn shapes(program: &Program, roots: impl IntoIterator<Item = TypeId>) -> Vec<Shape> {
    let types = &program.types;
    let instances: HashSet<TypeId> = program.classes.iter().map(|class| class.instance).collect();
    let mut pending: Vec<TypeId> = roots.into_iter().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    while let Some(id) = pending.pop() {
        if seen.insert(id) {
            out.extend(shape(types, &instances, id));
            pending.extend(parts(types, id));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The types that `id` is written with, one step down.
fn parts(types: &Interner, id: TypeId) -> Vec<TypeId> {
    match types.get(id) {
        Type::Object { properties, calls } => {
            let of_calls = calls.iter().flat_map(|call| {
                let params = call.params.iter().map(|p| p.ty).chain(call.this);
                let constraints = call.type_params.iter().filter_map(|p| types.constraint(*p));
                params.chain(constraints).chain([call.ret]).chain(call.predicate.and_then(|p| p.ty))
            });
            properties.iter().map(|p| p.ty).chain(of_calls).collect()
        }
        Type::Array { element, .. } => vec![*element],
        Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => elements.clone(),
        Type::EnumMember { value, .. } => vec![*value],
        Type::Param(param) => types.constraint(*param).into_iter().collect(),
        Type::Instance { generic, args } => args.iter().copied().chain([types.generic_body(*generic)]).collect(),
        Type::Class(class) => types.class_shape(*class).into_iter().collect(),
        Type::Utility { args, .. } => args.clone(),
        _ => Vec::new(),
    }
}

/// What `id` is made of, when its text says only its name.
fn shape(types: &Interner, instances: &HashSet<TypeId>, id: TypeId) -> Option<Shape> {
    let shown = types.display(id);
    let named = types.name(id).is_some();
    let made = |class: bool, mut members: Vec<Member>| {
        members.sort();
        Some(Shape { name: shown.clone(), class, members })
    };
    match types.get(id) {
        Type::Object { .. } if named => made(instances.contains(&id), members(types, id)),
        Type::Union(all) if named => made(false, all.iter().map(|m| Member::plain("", types.display(*m))).collect()),
        Type::EnumMember { value, .. } => made(false, vec![Member::plain("", types.display(*value))]),
        Type::Class(class) => made(true, members(types, types.class_shape(*class)?)),
        Type::Param(param) => {
            let constraint = types.display(types.constraint(*param)?);
            made(false, vec![Member::plain("", constraint)])
        }
        Type::Instance { generic, .. } => {
            let body = types.generic_body(*generic);
            let name = shown.split('<').next().unwrap_or(&shown).to_owned();
            let made_of = match types.get(body) {
                Type::Object { .. } => members(types, body),
                _ => vec![Member::plain("", types.display(body))],
            };
            Some(Shape { name, class: instances.contains(&body), members: made_of })
        }
        _ => None,
    }
}

/// The members of an object type.
fn members(types: &Interner, id: TypeId) -> Vec<Member> {
    let Type::Object { properties, calls } = types.get(id) else { return Vec::new() };
    let of_call = |name: &str, id: TypeId| match types.get(id) {
        Type::Object { calls, .. } => {
            calls.iter().map(|c| Member::plain(name, types.display_call(c))).collect::<Vec<_>>()
        }
        _ => Vec::new(),
    };
    let member = |p: &Property| Member {
        name: p.name.clone(),
        ty: types.display(p.ty),
        optional: p.optional,
        readonly: p.readonly,
        hidden: p.access != Access::Public,
    };
    let mut out: Vec<Member> = calls.iter().map(|c| Member::plain("()", types.display_call(c))).collect();
    for property in properties {
        if is_construct_key(&property.name) {
            out.extend(of_call("new", property.ty));
        } else if !is_signature_key(&property.name) {
            out.push(member(property));
        }
    }
    out.sort();
    out
}
