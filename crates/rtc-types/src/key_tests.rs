//! What `"key" in name` tells of the name, as the official compiler narrows it.

use rtc_swc::ast::Expr;

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{Place, Property, Type, TypeId, well_known};

impl Checker {
    /// `"key" in name`: the members of the type that may have the key (or that may lack it, where it does not hold),
    /// which are none for a type that always has it; an object without the key, or `unknown`, gains it with the type
    /// `unknown`.
    pub(crate) fn in_test(&mut self, key: &Expr, operand: &Expr, truthy: bool) -> Option<Fact> {
        if let Expr::PrivateName(name) = key {
            return self.private_test(name, operand, truthy);
        }
        let key = self.member_key_name(key, true)?;
        let (symbol, ty) = self.reference(operand)?;
        if ty == well_known::ERROR {
            return None;
        }
        let members = self.types.members(ty);
        let known = self.members_with(&members, &key, true);
        if !known.is_empty() {
            let kept = if truthy { known } else { self.members_with(&members, &key, false) };
            // Nothing is told of the only type of a name when it stays.
            let is_told = members.len() > 1 || kept.is_empty();
            return is_told.then(|| (symbol, self.types.union(&kept)));
        }
        if !truthy {
            return None;
        }
        self.with_unknown_key(ty, &key).map(|ty| (symbol, ty))
    }

    /// `ty`, whose declaration has no property `key`, with that property.
    fn with_unknown_key(&mut self, ty: TypeId, key: &str) -> Option<TypeId> {
        let property = Property::new(key, well_known::UNKNOWN);
        if matches!(self.types.get(ty), Type::Union(_) | Type::Param(_) | Type::Intersection(_)) {
            if self.property(ty, key).is_some() {
                return None;
            }
            let holder = self.types.intern(Type::Object { properties: vec![property], calls: Vec::new() });
            return Some(self.types.intersect(&[ty, holder]));
        }
        let (mut properties, calls) = match self.types.get(ty).clone() {
            Type::Object { properties, calls } => (properties, calls),
            Type::Unknown | Type::NonPrimitive => (Vec::new(), Vec::new()),
            _ => return None,
        };
        properties.push(property);
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        Some(self.types.intern(Type::Object { properties, calls }))
    }

    /// Those of `members` that may have the property `key`, or that may lack it: an optional one may be there or not,
    /// unless it only says what the literals beside this one have.
    fn members_with(&mut self, members: &[TypeId], key: &str, present: bool) -> Vec<TypeId> {
        members.iter().copied().filter(|member| self.may_have(*member, key, present)).collect()
    }

    fn may_have(&mut self, member: TypeId, key: &str, present: bool) -> bool {
        let opened = self.types.expand(member);
        let parts = self.types.conjuncts(opened);
        if parts.len() > 1 {
            // One part with the property gives it to the whole.
            return if present {
                parts.into_iter().any(|part| self.may_have(part, key, true))
            } else {
                parts.into_iter().all(|part| self.may_have(part, key, false))
            };
        }
        match self.types.get(opened).clone() {
            Type::Object { properties, .. } => match properties.iter().find(|p| p.name == key) {
                Some(own) if present => own.place != Place::Absent,
                Some(own) => own.optional,
                // An index signature says that the property may be there, and it may be missing.
                None => !present || self.types.index_for(&properties, key).is_some(),
            },
            Type::Param(param) => {
                let bound = self.types.constraint(param).filter(|bound| *bound != opened);
                let Some(bound) = bound.filter(|bound| self.property(*bound, key).is_some()) else { return !present };
                present || self.types.members(bound).into_iter().any(|member| self.may_have(member, key, false))
            }
            _ => self.property(opened, key).is_some() == present,
        }
    }
}
