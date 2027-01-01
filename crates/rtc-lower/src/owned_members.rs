//! The members that a class of `std/` has and its interface does not. An object of the interface may be of
//! another class or a literal, so code of `std/` that reads one of these members asks first whether the object has it.

use std::sync::Arc;

use rtc_analysis::shapes::ShapeId;
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Access, Property, Type as Checked, TypeId};

use crate::context::{FunctionCx, Lower, ModuleCx};

impl ModuleCx<'_> {
    /// The member `name` of one of the types `receivers`, when it is of a class of `std/` whose interface lacks it. An
    /// object may be without a public one that is optional, as the `stack` of a `DOMException`: it reads as `undefined`.
    fn owned_member(&self, receivers: &[TypeId], name: &str) -> Option<Property> {
        let types = self.shared.types.borrow();
        let members = receivers.iter().flat_map(|ty| types.members(*ty)).flat_map(|ty| types.conjuncts(ty));
        members.into_iter().find_map(|ty| {
            let Checked::Object { properties, .. } = types.get(ty) else { return None };
            let own = properties.iter().find(|property| property.name == name)?;
            let asked = types.asked_by_interface(ty)?;
            let may_miss = own.optional && own.access == Access::Public;
            (!may_miss && !asked.iter().any(|property| property.name == name)).then(|| own.clone())
        })
    }

    /// Whether the objects of `shape` have the member `own`.
    fn has_owned(&self, shape: ShapeId, own: &Property) -> bool {
        let is_it = |property: &Property| {
            property.name == own.name
                && match own.access {
                    Access::Private(_) => property.access == own.access,
                    Access::Protected(_) | Access::Public => !matches!(property.access, Access::Private(_)),
                }
        };
        self.shapes().shapes[shape].properties.iter().any(is_it)
    }

    /// The shapes that a value of one of the types `receivers` may have where its member `name` is read: only those with
    /// the member, when it is one that [`FunctionCx::ask_owner`] asks for.
    pub fn admitted_with(&self, receivers: &[TypeId], name: &str) -> Arc<[ShapeId]> {
        let all = self.admitted(receivers);
        let Some(own) = self.owned_member(receivers, name) else { return all };
        all.iter().copied().filter(|shape| self.has_owned(*shape, &own)).collect()
    }

    /// Whether some value of the types `receivers` may lack the member `name` of the class that has their place.
    pub fn may_lack(&self, receivers: &[TypeId], name: &str) -> bool {
        self.owned_member(receivers, name)
            .is_some_and(|own| self.admitted(receivers).iter().any(|shape| !self.has_owned(*shape, &own)))
    }
}

impl FunctionCx<'_, '_> {
    /// Throws `ERR_BAD_CAST` when `object`, of one of the types `receivers`, lacks the member `name` that only the class
    /// of `std/` has. It costs nothing in a program without another object of the interface.
    pub fn ask_owner(&mut self, object: Value, (receivers, name, span): (&[TypeId], &str, Span)) -> Lower<()> {
        let is_known = self.exact.contains_key(&object) || self.cx.class_of(self.body.type_of(object)).is_some();
        if is_known || !self.cx.may_lack(receivers, name) {
            return Ok(());
        }
        let owner = self.body.block();
        for shape in self.cx.admitted_with(receivers, name).iter() {
            let Type::Struct(shape) = self.cx.own_shape_type(*shape, span)? else { continue };
            let next = self.body.block();
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, owner, next);
            self.body.go_to(next);
        }
        self.fail_cast(receivers[0], &Type::Undefined);
        self.body.go_to(owner);
        Ok(())
    }
}
