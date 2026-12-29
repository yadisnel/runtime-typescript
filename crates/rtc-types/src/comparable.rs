//! The comparable relation of a type assertion (007 FR-002): what assignability asks, except that a property may be
//! optional where the other type needs it, one member of a union is enough, and a text or a number is one of the members
//! of an enum with its value.

use rtc_swc::ast::{ObjectLit, Prop, PropOrSpread};

use crate::binder::Checker;
use crate::indexed_types::INDEXED;
use crate::intern::{Access, Property, Type, TypeId, well_known};
use crate::type_ops::KEYOF;

/// How many types inside each other are compared: a deeper pair is taken as one that overlaps.
const DEEPEST: usize = 8;

impl Checker {
    /// Whether a value of `source` may be one of `target`, as an assertion asks.
    pub(crate) fn overlaps(&mut self, source: TypeId, target: TypeId) -> bool {
        self.overlaps_within(source, target, DEEPEST)
    }

    fn overlaps_within(&mut self, source: TypeId, target: TypeId, depth: usize) -> bool {
        if depth == 0 || self.assignable(source, target) {
            return true;
        }
        // Nothing is asked of a mapped type that waits for a type parameter, unless it makes its properties optional.
        if [source, target].iter().any(|ty| self.types.template(*ty).is_some_and(|template| !template.optional)) {
            return true;
        }
        let (source, target) = (self.waiting_as(source), self.waiting_as(target));
        let (sources, targets) = (self.known_members(source), self.compared_members(target));
        sources.iter().any(|s| targets.iter().any(|t| self.member_overlaps((source, *s), (target, *t), depth)))
    }

    /// What is known of `ty` when it is a conditional, a mapped or a utility type that waits, or itself.
    fn waiting_as(&self, ty: TypeId) -> TypeId {
        match self.types.get(ty) {
            Type::Utility { name, .. } if ![INDEXED, KEYOF].contains(&&**name) => self.read_as(ty),
            _ => ty,
        }
    }

    /// The members of the type of a value: the keys of an unknown type are texts, numbers or symbols.
    fn known_members(&mut self, ty: TypeId) -> Vec<TypeId> {
        match self.types.get(ty) {
            Type::Utility { name, .. } if name == KEYOF => {
                vec![well_known::STRING, well_known::NUMBER, well_known::SYMBOL]
            }
            _ => self.compared_members(ty),
        }
    }

    /// The same for a member of each type, given after its type.
    fn member_overlaps(
        &mut self,
        (whole_source, source): (TypeId, TypeId),
        (whole_target, target): (TypeId, TypeId),
        depth: usize,
    ) -> bool {
        // Nothing is known of a parameter without a constraint, so any value may be one of it.
        if matches!(self.types.get(source), Type::Param(_)) {
            return source == whole_source && !matches!(self.types.get(target), Type::Param(_));
        }
        if (source, target) != (whole_source, whole_target)
            && !matches!(self.types.get(target), Type::Param(_))
            && self.assignable(source, target)
        {
            // A value of the constraint of a parameter need not be one of the parameter.
            return !self.types.mentions_param(whole_target) || self.types.members(whole_target).contains(&target);
        }
        let (source, target) = (self.types.expand(source), self.types.expand(target));
        match (self.types.get(source).clone(), self.types.get(target).clone()) {
            (Type::StringLiteral(_) | Type::NumberLiteral(_), Type::EnumMember { value, .. }) => source == value,
            (Type::Array { element: from, readonly: held }, Type::Array { element: to, readonly }) => {
                (readonly || !held) && self.overlaps_within(from, to, depth - 1)
            }
            (Type::Object { properties: from, .. }, Type::Object { properties: to, calls }) if calls.is_empty() => {
                to.iter().all(|wanted| self.property_overlaps(&from, wanted, depth))
            }
            _ => false,
        }
    }

    /// Whether `from`, the properties of an object, have what `wanted` asks.
    fn property_overlaps(&mut self, from: &[Property], wanted: &Property, depth: usize) -> bool {
        let Some(found) = from.iter().find(|p| p.name == wanted.name) else { return wanted.optional };
        // A private or a protected member is the one of its class.
        let is_public = found.access == Access::Public && wanted.access == Access::Public;
        is_public && self.overlaps_within(found.ty, wanted.ty, depth - 1)
    }

    /// Whether every key of a literal names its property: one known by its type alone may name any.
    pub(crate) fn has_known_keys(&mut self, literal: &ObjectLit) -> bool {
        literal.props.iter().all(|prop| match prop {
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::KeyValue(pair) => self.literal_key_name(&pair.key, true).is_some(),
                _ => true,
            },
            PropOrSpread::Spread(_) => true,
        })
    }

    /// `{ … }[key]`, an element of an object literal read where it is written: a name it does not have gives `undefined`
    /// (TS2339), and any other text or number one of its values or `undefined`.
    pub(crate) fn literal_element(&mut self, object: TypeId, key: TypeId, at: rtc_swc::common::Span) -> Option<TypeId> {
        let expanded = self.types.expand(object);
        let Type::Object { properties, .. } = self.types.get(expanded).clone() else { return None };
        if self.indexed_by_signature(expanded, key).is_some() {
            return None;
        }
        if matches!(self.types.get(key), Type::String | Type::Number) {
            let values: Vec<TypeId> = properties.iter().map(|p| p.ty).chain([well_known::UNDEFINED]).collect();
            return Some(self.types.union(&values));
        }
        let [name] = self.literal_keys(key).try_into().ok()?;
        if self.property(expanded, &name).is_some() {
            return None;
        }
        let shown = self.types.display(object);
        self.report_official(2339, at, format!("Property '{name}' does not exist on type '{shown}'."));
        Some(well_known::UNDEFINED)
    }
}
