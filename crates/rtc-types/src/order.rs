//! The declaration order of the properties of object types (008 FR-001, 010 `contracts/layouts.md`). An object type
//! keeps its properties sorted by name, so types that differ only in their order are one type; its fields are laid
//! out in the order of the declaration that made the type first.

use crate::intern::{Interner, Property, Signature, Type, TypeId};

impl Interner {
    /// The object type of `properties`, given in their declaration order.
    pub fn object(&mut self, properties: Vec<Property>, calls: Vec<Signature>) -> TypeId {
        let order: Vec<String> = properties.iter().map(|p| p.name.clone()).collect();
        let mut properties = properties;
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        let id = self.intern(Type::Object { properties, calls });
        self.orders.entry(id).or_insert(order);
        id
    }

    /// Interns `ty`, an object type with properties of `source`, in the order of `source`.
    pub(crate) fn object_like(&mut self, source: TypeId, ty: Type) -> TypeId {
        let id = self.intern(ty);
        if let Some(order) = self.orders.get(&source).cloned() {
            self.orders.entry(id).or_insert(order);
        }
        id
    }

    /// Whether `id` is the type of the objects of a class.
    #[must_use]
    pub fn is_of_class(&self, id: TypeId) -> bool {
        let Type::Object { properties, .. } = self.get(id) else { return false };
        properties.iter().any(|p| p.name == crate::inferred_members::CLASS)
    }

    /// The place among the classes of the program of the one whose objects are of type `id`, also with type arguments.
    #[must_use]
    pub fn class_place(&self, id: TypeId) -> Option<usize> {
        let Type::Object { properties, .. } = self.get(id) else { return None };
        let tag = properties.iter().find(|p| p.name == crate::inferred_members::CLASS)?.ty;
        let Type::NumberLiteral(bits) = self.get(tag) else { return None };
        // The tag is written from a whole number, so its text is the one of that number.
        f64::from_bits(*bits).to_string().parse().ok()
    }

    /// The properties of an object type in their declaration order; the ones no declaration ordered come last, by
    /// name. Empty for any other type.
    #[must_use]
    pub fn declared_properties(&self, id: TypeId) -> Vec<Property> {
        let Type::Object { properties, .. } = self.get(id) else { return Vec::new() };
        let order = self.orders.get(&id).map_or(&[][..], Vec::as_slice);
        let ordered = order.iter().filter_map(|name| properties.iter().find(|p| p.name == *name));
        let rest = properties.iter().filter(|p| !order.contains(&p.name));
        // The member that names a class is no field of its instances.
        ordered.chain(rest).filter(|p| p.name != crate::inferred_members::CLASS).cloned().collect()
    }
}
