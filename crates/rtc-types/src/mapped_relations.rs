//! What fits a mapped type that waits for a type parameter (007 FR-001): the type it goes through when it keeps its
//! properties, another mapped type over the same keys, and an empty object when it asks for no property.

use crate::intern::{Interner, Type, TypeId, is_signature_key, well_known};
use crate::relate::Relations;
use crate::type_ops::KEYOF;

/// What a mapped type that waits gives for any of its keys.
#[derive(Clone, Debug)]
pub struct Template {
    /// The type it goes through the keys of, `T` in `keyof T`; none for one over other keys.
    pub source: Option<TypeId>,
    /// Which of the names the mapped type reads that type is.
    pub position: Option<usize>,
    /// Its keys.
    pub keys: TypeId,
    /// The type parameter that stands for each key.
    pub key: u32,
    /// The name that `as` gives the property of that key.
    pub name: Option<TypeId>,
    /// What it gives for that key.
    pub value: TypeId,
    /// What the type it goes through has for that key, `T[P]`.
    pub own: Option<TypeId>,
    /// Whether it makes its properties optional.
    pub optional: bool,
    /// Whether it makes them required.
    pub required: bool,
}

impl Relations {
    /// Whether `source` fits `target` when that is a mapped type that waits.
    pub(crate) fn fits_mapped(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        let Some(to) = types.template(target).cloned() else { return self.copy_fits(types, source, target) };
        if to.optional && is_empty_object(types, source) {
            return true;
        }
        if let Some(from) = types.template(source).cloned() {
            return self.mapped_fits_mapped(types, &from, &to);
        }
        if let Some((object, own)) = to.copied(types)
            && !to.required
            && types.waits(source)
            && self.assignable(types, source, object)
        {
            // Each property of `T` fits a template that takes `T[P]`, if `as` only leaves some of them out.
            let key = types.intern(Type::Param(to.key));
            let keeps_names = to.name.is_none_or(|name| self.assignable(types, name, key));
            return keeps_names && self.assignable(types, own, to.value);
        }
        if to.name.is_some() {
            return false;
        }
        self.object_fits_mapped(types, source, &to)
    }

    /// A mapped type that waits and copies every property of the type parameter `target` fits it, unless they may be left
    /// out.
    fn copy_fits(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        let Some(from) = types.template(source).cloned() else { return false };
        let Some((object, own)) = from.copied(types) else { return false };
        if object != target || from.optional || from.name.is_some() || from.value != own {
            return false;
        }
        let every_key = types.intern(Type::Utility { name: KEYOF.to_owned(), args: vec![target] });
        self.assignable(types, every_key, from.keys)
    }

    /// An object fits a mapped type over keys it has, or one that makes them optional when it has any of them, if what it
    /// has there fits.
    fn object_fits_mapped(&mut self, types: &mut Interner, source: TypeId, to: &Template) -> bool {
        let opened = types.expand(source);
        let Type::Object { properties, .. } = types.get(opened).clone() else { return false };
        if to.required || types.mentions_any(to.value, &[to.key]) {
            return false;
        }
        let named = |types: &mut Interner, name: &str| types.intern(Type::StringLiteral(name.to_owned()));
        let own: Vec<_> = properties.iter().filter(|p| !is_signature_key(&p.name)).collect();
        if to.optional {
            let mut kept = own.into_iter().filter(|p| {
                let key = named(types, &p.name);
                self.assignable(types, key, to.keys)
            });
            let kept: Vec<TypeId> = kept.by_ref().map(|p| p.ty).collect();
            let value = types.union(&[to.value, well_known::UNDEFINED]);
            return !kept.is_empty() && kept.into_iter().all(|ty| self.assignable(types, ty, value));
        }
        let given: Vec<TypeId> = own.iter().map(|p| named(types, &p.name)).collect();
        let given = types.union(&given);
        self.assignable(types, to.keys, given) && own.iter().all(|p| self.assignable(types, p.ty, to.value))
    }

    /// Two mapped types: the keys of the one expected are among those of the other, and what it takes for each fits.
    fn mapped_fits_mapped(&mut self, types: &mut Interner, from: &Template, to: &Template) -> bool {
        // Each asks more than the next: `-?`, no modifier and `?`.
        let asked = |template: &Template| u8::from(!template.required) + u8::from(template.optional);
        if asked(from) > asked(to) || !self.assignable(types, to.keys, from.keys) {
            return false;
        }
        // What is known of the values is told with the key of the one given.
        let named = [(to.key, types.intern(Type::Param(from.key)))];
        let same_names = match (from.name, to.name) {
            (None, None) => true,
            (Some(given), Some(name)) => types.substitute(name, &named) == given,
            _ => false,
        };
        let wanted = types.substitute(to.value, &named);
        same_names && self.assignable(types, from.value, wanted)
    }
}

/// Whether a type is an object type without members, such as that of `{}`.
fn is_empty_object(types: &Interner, ty: TypeId) -> bool {
    matches!(types.get(ty), Type::Object { properties, calls } if properties.is_empty() && calls.is_empty())
}

impl Interner {
    /// What the mapped type `id` gives for any of its keys, if it waits and that is known.
    #[must_use]
    pub fn template(&self, id: TypeId) -> Option<&Template> {
        self.templates.get(&id)
    }

    /// Whether `id` is a mapped type that waits and gives each key a type that names none of `params`.
    pub(crate) fn is_same_for_any_key(&self, id: TypeId, params: &[u32]) -> bool {
        self.template(id).is_some_and(|given| given.name.is_none() && !self.mentions_any(given.value, params))
    }

    /// Records what the mapped type `id` gives for any of its keys.
    pub fn set_template(&mut self, id: TypeId, template: Template) {
        self.templates.insert(id, template);
    }
}
