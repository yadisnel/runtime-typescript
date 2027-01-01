//! The types the bodies of a class's methods and getters give, read through its instances.

use crate::binder::Checker;
use crate::intern::{Interner, Property, Type, TypeId};

/// The member that tells which class an instance is of, for the types its methods' bodies give.
pub(crate) const CLASS: &str = "\u{1}class";

impl Interner {
    /// The class that `member` of an instance type says that the instances are of, if it is the member that says so.
    #[must_use]
    pub fn class_told_by(&self, member: &Property) -> Option<u32> {
        match self.get(member.ty) {
            Type::NumberLiteral(bits) if member.name == CLASS => f64::from_bits(*bits).to_string().parse().ok(),
            _ => None,
        }
    }
}

impl Checker {
    /// The member that names class `id` in its instance type.
    pub(crate) fn class_tag(&mut self, id: u32) -> Property {
        let ty = self.types.intern(Type::NumberLiteral(f64::from(id).to_bits()));
        Property { optional: true, ..Property::new(CLASS, ty) }
    }

    /// The class whose instance the object type `object` is, told by its member of [`Self::class_tag`].
    pub(crate) fn tagged_class(&self, object: TypeId) -> Option<u32> {
        let tag = self.own_property(object, CLASS)?;
        (0..self.classes.len())
            .filter_map(|id| u32::try_from(id).ok())
            .find(|id| matches!(self.types.get(tag), Type::NumberLiteral(bits) if *bits == f64::from(*id).to_bits()))
    }

    /// The type the body of a method or a getter without a return type gives member `name` of an instance or of a
    /// class value, found in the class or in the ones it extends.
    pub(crate) fn inferred_member(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let (mut class, is_static) = if let Type::Class(id) = self.types.get(object) {
            (*id, true)
        } else {
            (self.tagged_class(object)?, false)
        };
        // What the type arguments of the object give the type parameters of the class, and then of its base.
        let mut map = self.types.origin(object).map(<[_]>::to_vec).unwrap_or_default();
        for _ in 0..=self.classes.len() {
            let waiting = self.type_late_member(class, is_static, name);
            let known = self.declared.inferred_members.get(&(class, is_static, name.to_owned())).copied();
            if let Some(found) = waiting.or(known) {
                let params = &self.classes[class as usize].construct.type_params;
                let inside = self.is_inside(class) && !self.types.has_several_origins(object);
                let own = is_static || inside || params.iter().all(|p| map.iter().any(|(q, _)| p == q));
                if !own {
                    return None;
                }
                let found = self.types.substitute(found, &map);
                let base = self.classes[class as usize].instance;
                return Some(if is_static { found } else { self.returning_receiver(found, base, object) });
            }
            let info = &self.classes[class as usize];
            class = info.base?;
            let given = info.base_arguments.clone();
            map = given.into_iter().map(|(p, ty)| (p, self.types.substitute(ty, &map))).collect();
        }
        None
    }

    /// Whether class `id`, whose type parameters stand for themselves there, is being checked.
    fn is_inside(&self, id: u32) -> bool {
        self.class_stack.last() == Some(&id)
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
