//! Index signatures and the keys they take (007 FR-001): `string`, `number`, or a template literal type, which takes the
//! names that are among its texts.

use rtc_swc::ast::{TsFnParam, TsIndexSignature};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{Interner, NUMBER_INDEX_KEY, Property, STRING_INDEX_KEY, Type, TypeId, well_known};

/// How the name of the member that holds an index signature by a template literal type begins.
pub(crate) const TEMPLATE_INDEX: &str = "\u{1}[template:";

impl Interner {
    /// The name of the member that holds the index signature by `key`; none for a type no signature is of.
    pub(crate) fn index_key(&self, key: TypeId) -> Option<String> {
        match key {
            well_known::STRING => Some(STRING_INDEX_KEY.to_owned()),
            well_known::NUMBER => Some(NUMBER_INDEX_KEY.to_owned()),
            _ if matches!(self.get(key), Type::Template { .. }) => Some(format!("{TEMPLATE_INDEX}{}]", key.index())),
            _ => None,
        }
    }

    /// The type of the keys that the index signature held by the member `name` takes; none for any other member.
    pub(crate) fn index_type(name: &str) -> Option<TypeId> {
        match name {
            STRING_INDEX_KEY => Some(well_known::STRING),
            NUMBER_INDEX_KEY => Some(well_known::NUMBER),
            _ => name.strip_prefix(TEMPLATE_INDEX)?.strip_suffix(']')?.parse().ok().map(TypeId::from_index),
        }
    }

    /// Whether the index signature by `index` takes the property `name`.
    pub(crate) fn index_takes(&mut self, index: TypeId, name: &str) -> bool {
        match index {
            well_known::STRING => true,
            well_known::NUMBER => name.parse::<f64>().is_ok(),
            _ => {
                let name = self.intern(Type::StringLiteral(name.to_owned()));
                self.text_fits(name, index)
            }
        }
    }

    /// The index signature of `properties` that takes the property `name`: one by `string` when no other does.
    pub(crate) fn index_for<'p>(&mut self, properties: &'p [Property], name: &str) -> Option<&'p Property> {
        let takes = |property: &&Property| {
            Self::index_type(&property.name)
                .is_some_and(|index| index != well_known::STRING && self.index_takes(index, name))
        };
        let narrow = properties.iter().find(takes);
        narrow.or_else(|| properties.iter().find(|property| property.name == STRING_INDEX_KEY))
    }
}

impl Checker {
    /// The members that hold an index signature, one for each type of its key; no program can name them.
    pub(crate) fn index_signature(&mut self, index: &TsIndexSignature) -> Vec<Property> {
        let Some(TsFnParam::Ident(binding)) = index.params.first() else { return Vec::new() };
        let (Some(key), Some(value)) = (&binding.type_ann, &index.type_ann) else { return Vec::new() };
        let (key, ty) = (self.resolve(&key.type_ann), self.resolve(&value.type_ann));
        let names: Vec<String> =
            self.types.members(key).into_iter().filter_map(|key| self.types.index_key(key)).collect();
        names.into_iter().map(|name| Property { readonly: index.readonly, ..Property::new(&name, ty) }).collect()
    }

    /// What `properties` say of the property `name` of a value: the property itself, or the index signature that takes it.
    pub(crate) fn wanted_property<'p>(&mut self, properties: &'p [Property], name: &str) -> Option<&'p Property> {
        properties.iter().find(|p| p.name == name).or_else(|| self.types.index_for(properties, name))
    }

    /// Records that the `Record` or the mapped type at `at` has the keys `keys`, when some of them name no property.
    pub(crate) fn note_open_record(&mut self, keys: TypeId, at: Span) {
        if self.types.members(keys).into_iter().any(|key| self.types.index_key(key).is_some()) {
            self.ir.open_records.insert((self.file, at));
        }
    }

    /// What the index signature by a template literal type of `object` that takes every text of `key` gives.
    pub(crate) fn indexed_by_template(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        let Type::Object { properties, .. } = self.types.get(object).clone() else { return None };
        let mut templates = properties.iter().filter(|property| property.name.starts_with(TEMPLATE_INDEX));
        let taken = templates
            .find(|property| Interner::index_type(&property.name).is_some_and(|index| self.assignable(key, index)));
        taken.map(|property| property.ty)
    }
}
