//! The classes of a program that extend a global of the library which is a class of `std/lang/` (019 FR-005): linking
//! makes `class Cache extends Map<string, number>` extend that class. What it inherits comes from the class then, with
//! the fields its objects need, and what it declares itself stays.

use std::collections::{HashMap, HashSet};

use crate::inferred_members::CLASS;
use crate::intern::{Interner, Property, Signature, Type, TypeId};
use crate::ir::{ClassIr, ModuleIr, Program};
use crate::private_names;

/// Makes each class that extends a global of the library extend the class that `bases` has for its name. Those classes,
/// the ones with a private name of an ancestor, and the ones that extend any of them, get what they inherit again.
pub(crate) fn extend(program: &mut Program, modules: &mut [ModuleIr], bases: &HashMap<&'static str, usize>) {
    let mut changed: HashSet<usize> = HashSet::new();
    for id in 0..program.classes.len() {
        let library = program.classes[id].base.and_then(|base| program.classes[base].library.as_deref());
        if let Some(base) = library.and_then(|name| bases.get(name)).copied() {
            program.classes[id].base = Some(base);
            changed.insert(id);
        }
    }
    let names = private_names::separated(&program.classes);
    private_names::write(&program.classes, modules, &names);
    changed.extend(names.keys());
    // A class comes after the one it extends.
    let mut order: Vec<usize> = (0..program.classes.len()).collect();
    order.sort_by_key(|id| ancestors(&program.classes, *id).count());
    let none = HashMap::new();
    for id in order {
        let Some(base) = program.classes[id].base else { continue };
        if changed.contains(&id) || changed.contains(&base) {
            changed.insert(id);
            let base = program.classes[base].clone();
            inherit(&mut program.types, &mut program.classes[id], &base, names.get(&id).unwrap_or(&none));
        }
    }
}

/// The classes that the class `id` extends, the nearest one first.
pub(crate) fn ancestors(classes: &[ClassIr], id: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(classes[id].base, |base| classes[*base].base)
}

/// Gives `class` what it inherits from `base`; `names` are the new names of its private members.
fn inherit(types: &mut Interner, class: &mut ClassIr, base: &ClassIr, names: &HashMap<String, String>) {
    let renamed = |name: &mut String| {
        if let Some(new) = names.get(name) {
            name.clone_from(new);
        }
    };
    let mut known = types.declared_properties(class.instance);
    known.iter_mut().chain(&mut class.statics).for_each(|member| renamed(&mut member.name));
    class.own.instance.iter_mut().chain(&mut class.own.statics).for_each(renamed);
    let params = base.construct.type_params.iter().copied();
    let map: Vec<(u32, TypeId)> = params.zip(class.base_arguments.iter().copied()).collect();
    let before = class.instance;
    let after = instance(types, (class, known), base.instance, &map);
    if let Some(generic) = types.generic_with_body(before).filter(|_| after != before) {
        types.change_body(generic, after);
    }
    class.instance = after;
    class.construct.ret = after;
    if !class.own.constructor {
        class.overloads = base.overloads.iter().map(|call| constructing(types, class, call, &map)).collect();
        class.construct = constructing(types, class, &base.construct, &map);
    }
    let own = class.statics.iter().filter(|p| class.own.statics.contains(&p.name));
    let inherited = base.statics.iter().filter(|p| !class.own.statics.contains(&p.name));
    let mut statics: Vec<Property> = inherited.chain(own).cloned().collect();
    statics.sort_by(|a, b| a.name.cmp(&b.name));
    class.statics = statics;
}

/// The signature with which `class` makes an object as `call`, one of its base with the type arguments `map`, does.
fn constructing(types: &mut Interner, class: &ClassIr, call: &Signature, map: &[(u32, TypeId)]) -> Signature {
    let plain = Signature { type_params: Vec::new(), ..call.clone() };
    Signature { params: types.substitute_signature(&plain, map).params, ..class.construct.clone() }
}

/// The type of the objects of `class`, whose members were `known`, and whose base has objects of type `base` with the
/// type arguments `map`.
fn instance(
    types: &mut Interner,
    (class, known): (&ClassIr, Vec<Property>),
    base: TypeId,
    map: &[(u32, TypeId)],
) -> TypeId {
    let tag = types.object_properties(class.instance).into_iter().flatten().find(|p| p.name == CLASS);
    let base = types.substitute(base, map);
    let inherited = types.declared_properties(base).into_iter().filter(|p| !class.own.instance.contains(&p.name));
    let mut properties: Vec<Property> = Vec::new();
    for property in inherited {
        let seen = known.iter().find(|p| p.name == property.name).map(|p| p.ty);
        let ty = returning_itself(types, (property.ty, base), seen, class.instance);
        properties.push(Property { ty, ..property });
    }
    properties.extend(known.into_iter().filter(|p| class.own.instance.contains(&p.name)));
    properties.extend(tag);
    let made = types.object(properties, Vec::new());
    types.set_name(made, &class.name);
    made
}

/// The type `method` of a member that a class whose objects are `instance` inherits from one whose objects are `base`.
/// One that gives the object it is called on, as `seen` says, the type the program knows it by, gives one of the class.
fn returning_itself(
    types: &mut Interner,
    (method, base): (TypeId, TypeId),
    seen: Option<TypeId>,
    instance: TypeId,
) -> TypeId {
    let Some(Type::Object { calls: known, .. }) = seen.map(|ty| types.get(ty).clone()) else { return method };
    let Some(itself) = known.iter().map(|call| call.ret).find(|ret| types.expand(*ret) == instance) else {
        return method;
    };
    let Type::Object { properties, mut calls } = types.get(method).clone() else { return method };
    for call in &mut calls {
        if types.expand(call.ret) == base {
            call.ret = itself;
        }
    }
    types.intern(Type::Object { properties, calls })
}
