//! The index signatures an object literal takes from its computed keys: `{ [name]: 1 }`, with a `name` of type `string`,
//! is `{ [x: string]: number }`.

use rtc_swc::ast::{Expr, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{NUMBER_INDEX_KEY, Property, STRING_INDEX_KEY, TypeId, is_index_key, well_known};

impl Checker {
    /// The index signature a key of type `key` that names no property belongs to; none for a symbol or for a type that
    /// is no key.
    fn literal_index(&mut self, key: TypeId) -> Option<&'static str> {
        if self.assignable(key, well_known::NUMBER) {
            return Some(NUMBER_INDEX_KEY);
        }
        let symbol = self.assignable(key, well_known::SYMBOL);
        let keys = self.types.union(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
        (!symbol && self.assignable(key, keys)).then_some(STRING_INDEX_KEY)
    }

    /// The value of a computed key of type `key` that names no property, as the index signature it belongs to.
    pub(crate) fn indexed_value(&mut self, key: TypeId, value: &Expr, expected: Option<TypeId>) -> Option<Property> {
        let Some(index) = self.literal_index(key) else {
            self.check_expr(value, None);
            return None;
        };
        let context = expected.and_then(|expected| self.index_context(expected, index));
        let ty = self.check_expr(value, context);
        let keep = context.is_some_and(|context| self.context_keeps(context, ty));
        let ty = if keep { ty } else { self.widen_value(value, ty) };
        Some(Property::new(index, ty))
    }

    /// The value of a computed key without a name held against the index signatures among `properties`, those of
    /// `target`: a misfit is of the whole literal, at `at`. Whether the key may still name a property of `target`.
    pub(crate) fn elaborate_index(&mut self, prop: &Prop, properties: &[Property], target: TypeId, at: Span) -> bool {
        let is_open = self.elaborate_indexed(prop, properties, target, at);
        self.check_literal_name(prop);
        is_open
    }

    fn elaborate_indexed(&mut self, prop: &Prop, properties: &[Property], target: TypeId, at: Span) -> bool {
        let Prop::KeyValue(pair) = prop else { return true };
        let Err(key) = self.literal_key(&pair.key, true) else { return true };
        let wanted: Vec<Property> = properties.iter().filter(|p| is_index_key(&p.name)).cloned().collect();
        let index = self.literal_index(key);
        let own = |name: &str| wanted.iter().find(|property| property.name == name);
        let context = index.and_then(own).or_else(|| own(STRING_INDEX_KEY)).or_else(|| wanted.first());
        let ty = self.check_expr(&pair.value, context.map(|property| property.ty));
        if let Some((index, wanted)) = index.zip(context)
            && !self.assignable(ty, wanted.ty)
        {
            let ty = self.widen_value(&pair.value, ty);
            let given = self.types.object(vec![Property::new(index, ty)], Vec::new());
            let message = self.not_assignable(given, target, false);
            self.report(crate::codes::NOT_ASSIGNABLE, at, message);
        }
        false
    }

    /// What `expected` says of the value of a key of the signature `index`.
    fn index_context(&mut self, expected: TypeId, index: &str) -> Option<TypeId> {
        self.contextual_property(expected, index).or_else(|| self.contextual_property(expected, STRING_INDEX_KEY))
    }

    /// The properties of `object` with the signatures of its computed keys, whose values are `indexed`. A signature takes
    /// the values of the named properties it covers too; a literal that spreads another object has none.
    pub(crate) fn with_literal_indexes(
        &mut self,
        object: &ObjectLit,
        mut properties: Vec<Property>,
        indexed: &[Property],
    ) -> Vec<Property> {
        if object.props.iter().any(|prop| matches!(prop, PropOrSpread::Spread(_))) {
            return properties;
        }
        for (index, numeric) in [(STRING_INDEX_KEY, false), (NUMBER_INDEX_KEY, true)] {
            if indexed.iter().all(|property| property.name != index) {
                continue;
            }
            let covers = |property: &&Property| {
                !numeric || property.name == index || crate::enum_constants::is_number_name(&property.name)
            };
            let named = properties.iter().filter(|property| !is_index_key(&property.name));
            let values: Vec<TypeId> = named.chain(indexed).filter(covers).map(|property| property.ty).collect();
            let ty = self.types.union(&values);
            properties.push(Property::new(index, ty));
        }
        properties
    }
}
