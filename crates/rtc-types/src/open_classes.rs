//! The classes of `std/` that take the place of an interface of the library. A program is checked with the interface,
//! which has none of the private members of the class, so what it calls a `TransformStream` may be an object of another
//! class or a literal. This table says which members of the class such an object may lack.

use std::collections::BTreeSet;

use crate::intern::{Access, Interner, Property, Type, TypeId};

impl Interner {
    /// Records that the class `class`, whose instances are `instance`, takes the place of the generic type `interface`.
    pub(crate) fn open_class(&mut self, class: usize, instance: TypeId, interface: u32) {
        let Ok(class) = u32::try_from(class) else { return };
        let body = self.expand(self.generic_body(interface));
        let asked: BTreeSet<String> = match self.get(body) {
            Type::Object { properties, .. } => {
                properties.iter().filter(|property| !property.optional).map(|property| property.name.clone()).collect()
            }
            _ => BTreeSet::new(),
        };
        let own = self.declared_properties(instance);
        let hidden_in = own.iter().filter_map(|property| property.access.owner());
        let ancestors: BTreeSet<u32> = hidden_in.filter(|owner| self.left_out.get(owner).is_none()).collect();
        // A class that this one extends, as `Body` of a `Response`, may have no interface: its private members are not in
        // the one of this class either.
        for ancestor in ancestors {
            self.left_out.insert(ancestor, BTreeSet::new());
        }
        let lacking =
            own.into_iter().filter(|p| p.access == Access::Public && !asked.contains(&p.name)).map(|p| p.name);
        // The class may take the place of several interfaces, as the one of the iterators does.
        let mut left_out = self.left_out.get(&class).cloned().unwrap_or_default();
        left_out.extend(lacking);
        self.left_out.insert(class, left_out);
        self.open_bodies.insert(instance, class);
    }

    /// The members that every value of the object type `ty` has, when `ty` is a class of `std/` with the place of an
    /// interface, or a class that extends one: those of the interface, with the types that the class gives them. None
    /// for any other type.
    #[must_use]
    pub fn asked_by_interface(&self, ty: TypeId) -> Option<Vec<Property>> {
        let Type::Object { properties, .. } = self.get(ty) else { return None };
        let mut body = self.opened_from(ty).map_or(ty, |(generic, _)| self.generic_body(generic));
        while let Type::Instance { generic, .. } = self.get(body) {
            body = self.generic_body(*generic);
        }
        let owners = properties
            .iter()
            .filter_map(|property| property.access.owner())
            .chain(self.open_bodies.get(&body).copied());
        let left_out: Vec<&BTreeSet<String>> = owners.filter_map(|class| self.left_out.get(&class)).collect();
        if left_out.is_empty() {
            return None;
        }
        let is_asked = |property: &&Property| match property.access.owner() {
            Some(class) => !self.left_out.contains(&class),
            None => !left_out.iter().any(|names| names.contains(&property.name)),
        };
        Some(properties.iter().filter(is_asked).cloned().collect())
    }
}
