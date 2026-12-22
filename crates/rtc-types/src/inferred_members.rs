//! The types the bodies of a class's methods and getters give, read through its instances (007 T013, FR-001).

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId};

/// The member that tells which class an instance is of, for the types its methods' bodies give.
pub(crate) const CLASS: &str = "\u{1}class";

impl Checker {
    /// The member that names class `id` in its instance type.
    pub(crate) fn class_tag(&mut self, id: u32) -> Property {
        let ty = self.types.intern(Type::NumberLiteral(f64::from(id).to_bits()));
        Property { optional: true, ..Property::new(CLASS, ty) }
    }

    /// The type the body of a method or a getter without a return type gives member `name` of an instance or of a
    /// class value, found in the class or in the ones it extends.
    pub(crate) fn inferred_member(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let (mut class, is_static) = if let Type::Class(id) = self.types.get(object) {
            (*id, true)
        } else {
            let tag = self.own_property(object, CLASS)?;
            let id = (0..self.classes.len()).filter_map(|id| u32::try_from(id).ok()).find(
                |id| matches!(self.types.get(tag), Type::NumberLiteral(bits) if *bits == f64::from(*id).to_bits()),
            )?;
            (id, false)
        };
        for _ in 0..=self.classes.len() {
            if let Some(found) = self.declared.inferred_members.get(&(class, is_static, name.to_owned())) {
                let found = *found;
                let base = self.classes[class as usize].instance;
                return Some(if is_static { found } else { self.returning_receiver(found, base, object) });
            }
            class = self.classes[class as usize].base?;
        }
        None
    }

    /// A method of type `method` that returns `this` gives the type of what it is called on: `object`, an instance of
    /// a class that extends the one whose instances are `base`.
    pub(crate) fn returning_receiver(&mut self, method: TypeId, base: TypeId, object: TypeId) -> TypeId {
        let Type::Object { properties, mut calls } = self.types.get(method).clone() else { return method };
        if base == object || calls.iter().all(|call| call.ret != base) {
            return method;
        }
        for call in calls.iter_mut().filter(|call| call.ret == base) {
            call.ret = object;
        }
        self.types.intern(Type::Object { properties, calls })
    }
}
