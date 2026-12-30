//! The declaration order of the properties of object types (008 FR-001, 010 `contracts/layouts.md`). An object type
//! keeps its properties sorted by name, so types that differ only in their order are one type; its fields are laid
//! out in the order of the declaration that made the type first. The same goes for a union of names, whose order is that
//! of the properties of a mapped type over it.

use std::collections::HashSet;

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

    /// The union of `members`, given in the order the program writes them.
    pub(crate) fn union_in_order(&mut self, members: &[TypeId]) -> TypeId {
        let order: Vec<TypeId> = members.iter().flat_map(|member| self.members_in_order(*member)).collect();
        let id = self.union(members);
        let Type::Union(kept) = self.get(id) else { return id };
        if self.name_orders.contains_key(&id) || !kept.iter().any(|member| self.literal_name(*member).is_some()) {
            return id;
        }
        let mut left: HashSet<TypeId> = kept.iter().copied().collect();
        let mut order: Vec<TypeId> = order.into_iter().filter(|member| left.remove(member)).collect();
        order.extend(kept.iter().filter(|member| left.contains(member)));
        self.name_orders.insert(id, order);
        id
    }

    /// The members of a union in the order the program first writes them, when some of them are names; the type itself
    /// when it is no union.
    pub(crate) fn members_in_order(&self, id: TypeId) -> Vec<TypeId> {
        self.name_orders.get(&id).cloned().unwrap_or_else(|| self.members(id))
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
