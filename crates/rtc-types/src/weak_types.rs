//! Types whose properties are all optional (007 FR-001): almost every value would fit one, so the official compiler
//! asks the value for at least one of the properties (TS2559).

use crate::binder::Checker;
use crate::intern::{Interner, Property, Type, TypeId, is_construct_key, is_index_key, is_signature_key};
use crate::relate::{Relations, apparent_member};

impl Relations {
    /// Whether `target` has only optional properties and `source`, which has some member, has none of them.
    pub(crate) fn shares_nothing(types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        let Type::Object { properties, calls } = types.get(target) else { return false };
        let is_weak = |p: &&Property| p.optional && !is_index_key(&p.name) && !is_signature_key(&p.name);
        let wanted: Vec<String> = named(properties).filter(is_weak).map(|p| p.name.clone()).collect();
        if !calls.is_empty() || wanted.is_empty() || wanted.len() != named(properties).count() {
            return false;
        }
        match types.get(source).clone() {
            Type::Object { properties, calls } => {
                let is_function = !calls.is_empty() || properties.iter().any(|p| is_construct_key(&p.name));
                let mut has = |name: &String| {
                    properties.iter().any(|p| p.name == *name)
                        || is_function && types.function_member(&calls, name).is_some()
                };
                (is_function || named(&properties).next().is_some()) && !wanted.iter().any(&mut has)
            }
            Type::String
            | Type::Template { .. }
            | Type::StringLiteral(_)
            | Type::Number
            | Type::Native(_)
            | Type::NumberLiteral(_)
            | Type::Boolean
            | Type::BooleanLiteral(_)
            | Type::BigInt
            | Type::BigIntLiteral(_)
            | Type::Symbol
            | Type::Array { .. }
            | Type::Tuple { .. } => !wanted.iter().any(|name| apparent_member(types, source, name).is_some()),
            Type::Class(class) => {
                !wanted.iter().any(|name| name == "prototype")
                    && types.class_shape(class).is_some_and(|shape| Self::shares_nothing(types, shape, target))
            }
            _ => false,
        }
    }
}

/// The properties of an object but the member that names its class.
fn named(properties: &[Property]) -> impl Iterator<Item = &Property> {
    properties.iter().filter(|p| p.name != crate::inferred_members::CLASS)
}

impl Checker {
    /// The message of TS2559 when it is why `source` does not fit `target`.
    pub(crate) fn nothing_in_common(&mut self, source: TypeId, target: TypeId) -> Option<String> {
        let to = self.non_null(target);
        let (from, to) = (self.types.expand(source), self.types.expand(to));
        if !Relations::shares_nothing(&mut self.types, from, to) {
            return None;
        }
        let (source, target) = (self.types.display(source), self.types.display(target));
        Some(format!("Type '{source}' has no properties in common with type '{target}'."))
    }
}
