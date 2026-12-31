//! `strict::method-write`: a method belongs to its class and not to each object, so no object has a place for another
//! function. A program cannot write one after the class is made, nor cover one with a field of a subclass.

use rtc_swc::ast::{Class, ClassMember, Expr, MemberExpr, ParamOrTsParamProp, Pat, PropName, TsParamPropParam};
use rtc_swc::common::{Span, Spanned};

use crate::classes::prop_name;
use crate::intern::{Interner, Place, Property, Type, TypeId};
use crate::ir::ClassIr;
use crate::strict_rules::{Rules, strip};

pub(crate) const METHOD_WRITE: &str = "strict::method-write";
/// The interface of the library that an object literal implements as well as the class of its name.
pub(crate) const ITERATOR: &str = "Iterator";

/// Reports the assignment to `member`, when it is a method of a class of the program or of the library.
pub(crate) fn assign_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let Some(name) = crate::detached::written(&member.prop) else { return };
    let Some(object) = rules.type_of(&member.obj) else { return };
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let holders = crate::detached::holders(types, object);
    let is_one =
        is_of_global(rules, &member.obj, object, &name) || holders.into_iter().any(|ty| is_method(rules, ty, &name));
    if is_one && !rules.is_reported(member.span) {
        let message = format!("the method '{name}' belongs to the class, and an object has no place for another one");
        rules.emit_at(METHOD_WRITE, member.span, message, format!("'{name}' is a method"));
    }
}

/// Whether `object`, of type `ty`, is a global with the function `name`, as `Math` with `max`.
fn is_of_global(rules: &mut Rules<'_>, object: &Expr, ty: TypeId, name: &str) -> bool {
    let is_global = matches!(strip(object), Expr::Ident(global) if rules.is_global(object, &global.sym));
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let property = types.object_properties(ty).and_then(|all| all.into_iter().find(|one| one.name == name));
    is_global && property.is_some_and(|property| has_method(types, &property))
}

/// Whether `name` is a method of the values of type `ty` that no object of the program can have written in it.
fn is_method(rules: &mut Rules<'_>, ty: TypeId, name: &str) -> bool {
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    if let Some(class) = program.classes.iter().find(|class| class.value == ty) {
        return class.statics.iter().any(|property| property.name == name && has_method(types, property));
    }
    if crate::detached::is_of_runtime(program, types, ty, name) {
        return true;
    }
    let is_of_library = program.library_interface_in(types, ty).is_some_and(|(interface, _)| {
        interface != ITERATOR
            && program.classes.iter().any(|class| class.name == interface && program.is_core(class.file))
    });
    let property = types.object_properties(ty).and_then(|all| all.into_iter().find(|one| one.name == name));
    property
        .is_some_and(|property| (is_of_library || property.place == Place::Prototype) && has_method(types, &property))
}

/// Whether `property` is a method, and not a field or an accessor that holds a function.
fn has_method(types: &mut Interner, property: &Property) -> bool {
    let ty = types.expand(property.ty);
    matches!(types.get(ty), Type::Object { calls, .. } if calls.iter().any(|call| call.method))
}

/// Reports the fields of `class` that have the name of a method that it inherits.
pub(crate) fn field_rule(rules: &mut Rules<'_>, class: &Class) {
    let Some(base) = declared(rules, class.span).and_then(|class| class.base) else { return };
    let base = &rules.program.classes[base];
    for (key, is_static) in fields(class) {
        let Some(name) = key.name else { continue };
        let program = rules.program;
        let types = rules.scratch.get_or_insert_with(|| program.types.clone());
        let members = if is_static { Some(base.statics.clone()) } else { types.object_properties(base.instance) };
        let inherited = members.unwrap_or_default().into_iter().find(|property| property.name == name);
        let is_covered = inherited.is_some_and(|property| {
            // One that is optional has no code in the class, and leaves its place to the field.
            !property.optional && (is_static || property.place == Place::Prototype) && has_method(types, &property)
        });
        if is_covered {
            let message = format!("the field '{name}' has the name of a method of the class '{}'", base.name);
            rules.emit_at(METHOD_WRITE, key.span, message, format!("write the method '{name}'"));
        }
    }
}

/// The class of the program whose declaration is in `span`: the outermost, whose name comes first.
fn declared<'a>(rules: &Rules<'a>, span: Span) -> Option<&'a ClassIr> {
    let is_inside = |class: &&ClassIr| class.file == rules.file && span.lo <= class.decl.lo && class.decl.hi <= span.hi;
    rules.program.classes.iter().filter(is_inside).min_by_key(|class| class.decl.lo)
}

/// The name of a field and where it is written.
struct Key {
    name: Option<String>,
    span: Span,
}

/// The fields that `class` gives to its objects, each with whether it is static.
fn fields(class: &Class) -> Vec<(Key, bool)> {
    let key = |name: &PropName| Key { name: prop_name(name), span: name.span() };
    let mut out = Vec::new();
    for member in &class.body {
        match member {
            ClassMember::ClassProp(prop) if !prop.declare && !prop.is_abstract => {
                out.push((key(&prop.key), prop.is_static));
            }
            ClassMember::Constructor(constructor) => {
                out.extend(constructor.params.iter().filter_map(parameter).map(|key| (key, false)));
            }
            _ => {}
        }
    }
    out
}

/// The field that a parameter of a constructor makes.
fn parameter(param: &ParamOrTsParamProp) -> Option<Key> {
    let ParamOrTsParamProp::TsParamProp(prop) = param else { return None };
    let name = match &prop.param {
        TsParamPropParam::Ident(name) => name,
        TsParamPropParam::Assign(assign) => match assign.left.as_ref() {
            Pat::Ident(name) => name,
            _ => return None,
        },
    };
    Some(Key { name: Some(name.id.sym.to_string()), span: name.id.span })
}
