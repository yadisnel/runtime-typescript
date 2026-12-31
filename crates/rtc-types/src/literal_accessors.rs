//! The accessors of an object literal, `{ get size() { … }, set size(value) { … } }`, as the property they make.

use rtc_swc::ast::{Function, GetterProp, ObjectLit, Param, Pat, Prop, PropName, PropOrSpread, SetterProp, TsTypeAnn};

use crate::binder::Checker;
use crate::check_decl::pattern_annotation;
use crate::classes::prop_name;
use crate::intern::{Place, Property, well_known};

impl Checker {
    /// The property `getter` makes, read-only when `object` has no setter of its name.
    pub(crate) fn getter_property(&mut self, object: &ObjectLit, getter: &GetterProp) -> Option<Property> {
        let name = self.literal_key_name(&getter.key, true)?;
        let ty = getter_annotation(object, getter).map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
        let key = self.property_key(&getter.key);
        Some(Property { readonly: setter_of(object, &getter.key).is_none(), key, ..Property::new(name, ty) })
    }

    /// The property `setter` makes: the one of its getter when `object` has one.
    pub(crate) fn setter_property(&mut self, object: &ObjectLit, setter: &SetterProp) -> Option<Property> {
        if let Some(getter) = object.props.iter().find_map(|prop| getter_of(prop, &setter.key)) {
            return self.getter_property(object, getter);
        }
        let name = self.literal_key_name(&setter.key, true)?;
        let ty = setter_annotation(setter).map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
        Some(Property { place: Place::SetOnly, key: self.property_key(&setter.key), ..Property::new(name, ty) })
    }
}

/// The type written for the property `getter` reads: its own, or the one of the parameter of its setter.
pub(crate) fn getter_annotation<'p>(object: &'p ObjectLit, getter: &'p GetterProp) -> Option<&'p TsTypeAnn> {
    let own = getter.function.return_type.as_deref();
    own.or_else(|| setter_annotation(setter_of(object, &getter.key)?))
}

/// Whether a member of an object literal is the getter of the property `key` names.
pub(crate) fn is_getter_of(member: &PropOrSpread, key: &PropName) -> bool {
    getter_of(member, key).is_some()
}

fn getter_of<'p>(member: &'p PropOrSpread, key: &PropName) -> Option<&'p GetterProp> {
    let PropOrSpread::Prop(member) = member else { return None };
    match member.as_ref() {
        Prop::Getter(getter) if same_name(&getter.key, key) => Some(getter),
        _ => None,
    }
}

/// The setter of the property `key` names.
fn setter_of<'p>(object: &'p ObjectLit, key: &PropName) -> Option<&'p SetterProp> {
    object.props.iter().find_map(|member| match member {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::Setter(setter) if same_name(&setter.key, key) => Some(setter),
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    })
}

fn same_name(one: &PropName, other: &PropName) -> bool {
    prop_name(one).is_some_and(|name| prop_name(other) == Some(name))
}

/// The parameter of a setter that takes the value: a `this` before it says what the setter is called on.
pub(crate) fn written_parameter(setter: &Function) -> Option<&Param> {
    setter.params.iter().find(|param| !matches!(&param.pat, Pat::Ident(name) if &*name.id.sym == "this"))
}

/// The type written for the parameter of a setter.
fn setter_annotation(setter: &SetterProp) -> Option<&TsTypeAnn> {
    let param = &written_parameter(&setter.function)?.pat;
    let param = if let Pat::Assign(assign) = param { &assign.left } else { param };
    match param {
        Pat::Ident(name) => name.type_ann.as_deref(),
        param => pattern_annotation(param),
    }
}
