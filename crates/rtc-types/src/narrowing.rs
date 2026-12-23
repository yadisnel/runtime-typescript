//! The type a test for another type leaves (007 T007, FR-003): `x instanceof C` and a call of `isText(x)`, as the
//! official compiler narrows them.

use rtc_swc::ast::{Expr, Lit, MemberProp};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, is_construct_key, well_known};

impl Checker {
    /// What is left of `ty` where it is an `asked`: each member that is one, `asked` for a member it is a kind of, and
    /// both at once for a type parameter that may be one. `by_class` for `instanceof`, which goes by the classes a
    /// value descends from instead of by its members.
    pub(crate) fn narrowed_to(&mut self, ty: TypeId, asked: TypeId, by_class: bool) -> TypeId {
        if ty == asked || ty == well_known::UNKNOWN || ty == well_known::ERROR {
            return asked;
        }
        let members = self.split(ty);
        let mut kept = Vec::new();
        for candidate in self.split(asked) {
            let mut related = Vec::new();
            for member in &members {
                related.extend(self.nearest(*member, candidate, by_class));
            }
            if related.is_empty() {
                for member in &members {
                    related.extend(self.open_to(*member, candidate));
                }
            }
            kept.extend(related);
        }
        if !kept.is_empty() {
            self.types.union(&kept)
        } else if self.assignable(asked, ty) {
            asked
        } else if self.assignable(ty, asked) {
            ty
        } else {
            self.types.intersect(&[ty, asked])
        }
    }

    /// What is left of `ty` where it is not an `asked`.
    pub(crate) fn narrowed_from(&mut self, ty: TypeId, asked: TypeId, by_class: bool) -> TypeId {
        let gone = if by_class { asked } else { self.narrowed_to(ty, asked, false) };
        let gone = self.split(gone);
        let mut kept = Vec::new();
        for member in self.split(ty) {
            let is_gone = if by_class { self.descends(member, asked) } else { gone.contains(&member) };
            if !is_gone {
                kept.push(member);
            }
        }
        self.types.union(&kept)
    }

    /// What `x instanceof class` asks `x` to be: an instance of the class, of a generic one with any arguments, the
    /// `prototype` of a constructor, or what its construct signatures make.
    pub(crate) fn tested_instance(&mut self, class: &Expr) -> Option<TypeId> {
        if let Expr::Ident(name) = class
            && let Some((params, generic)) = self.lookup_generic(&name.sym)
        {
            let args = vec![well_known::ERROR; params.len()];
            return Some(self.types.intern(Type::Instance { generic, args }));
        }
        let Some(value) = self.ir.type_of(self.file, class) else { return self.instance_of_class(class) };
        let value = self.types.expand(value);
        if let Type::Class(id) = self.types.get(value) {
            return Some(self.classes[*id as usize].instance);
        }
        if let Some(prototype) = self.own_property(value, "prototype").filter(|ty| *ty != well_known::ERROR) {
            return Some(prototype);
        }
        let Type::Object { properties, .. } = self.types.get(value).clone() else { return None };
        let made: Vec<TypeId> = properties
            .iter()
            .filter(|p| is_construct_key(&p.name))
            .flat_map(|p| match self.types.get(p.ty) {
                Type::Object { calls, .. } => calls.iter().map(|call| call.ret).collect(),
                _ => Vec::new(),
            })
            .collect();
        (!made.is_empty()).then(|| self.types.union(&made))
    }

    /// The members of a type, `boolean` as `true` and `false`.
    fn split(&mut self, ty: TypeId) -> Vec<TypeId> {
        // An alias that names itself stands for its members.
        let ty = self.opened(ty);
        let split = |m| if m == well_known::BOOLEAN { vec![well_known::TRUE, well_known::FALSE] } else { vec![m] };
        self.types.members(ty).into_iter().flat_map(split).collect()
    }

    /// The one of `member` and `asked` that is a kind of the other.
    fn nearest(&mut self, member: TypeId, asked: TypeId, by_class: bool) -> Option<TypeId> {
        if by_class {
            return if self.descends(member, asked) {
                Some(member)
            } else {
                self.descends(asked, member).then_some(asked)
            };
        }
        if self.is_kind_of(member, asked) { Some(member) } else { self.is_kind_of(asked, member).then_some(asked) }
    }

    /// Whether every value of type `asked` is a `member`, which has values of other kinds.
    pub(crate) fn is_wider(&mut self, member: TypeId, asked: TypeId) -> bool {
        member != well_known::NEVER && self.is_kind_of(asked, member) && !self.is_kind_of(member, asked)
    }

    /// A type parameter together with `asked`, when its constraint may be one.
    fn open_to(&mut self, member: TypeId, asked: TypeId) -> Option<TypeId> {
        let open = self.types.conjuncts(member).iter().any(|part| matches!(self.types.get(*part), Type::Param(_)));
        if !open {
            return None;
        }
        let parts = self.types.conjuncts(member);
        let known = self.types.constrained(&parts);
        self.assignable(asked, known).then(|| self.types.intersect(&[member, asked]))
    }

    /// Whether `from` fits `to` and has all its properties, those it may lack included.
    fn is_kind_of(&mut self, from: TypeId, to: TypeId) -> bool {
        if from == to {
            return true;
        }
        if !self.assignable(from, to) {
            return false;
        }
        let (source, target) = (self.types.expand(from), self.types.expand(to));
        match (self.types.get(source), self.types.get(target)) {
            (Type::Object { properties: own, .. }, Type::Object { properties: wanted, .. }) => {
                wanted.iter().all(|wanted| own.iter().any(|p| p.name == wanted.name))
            }
            _ => true,
        }
    }

    /// Whether a value of type `ty` was made by the class whose instances are `instance`, or by one derived from it.
    fn descends(&mut self, ty: TypeId, instance: TypeId) -> bool {
        if ty == instance || ty == well_known::NEVER || ty == well_known::ERROR {
            return true;
        }
        match self.types.get(ty).clone() {
            Type::Union(members) => return members.into_iter().all(|member| self.descends(member, instance)),
            Type::Intersection(members) => return members.into_iter().any(|member| self.descends(member, instance)),
            Type::Param(param) => {
                let constraint = self.types.constraint(param).filter(|constraint| *constraint != ty);
                return constraint.is_some_and(|constraint| self.descends(constraint, instance));
            }
            _ => {}
        }
        let Some(of) = self.class_of(instance) else {
            // The instances of a generic class differ in their arguments, and the library's are interfaces: their
            // members tell them.
            let is_object = !self.is_primitive(ty) && ty != self.empty_object() && ty != well_known::NON_PRIMITIVE;
            return is_object && self.is_kind_of(ty, instance);
        };
        let mut current = self.class_of(ty);
        // A class whose bases lead back to it is an error of its own.
        for _ in 0..self.classes.len() {
            match current {
                Some(class) if class == of => return true,
                Some(class) => current = self.classes[class as usize].base,
                None => return false,
            }
        }
        false
    }

    /// `name.constructor === C`: the members of the name's type that `C` makes, its instances but not those of a class
    /// that extends it, or the primitives of `Number` and the like. Nothing is known where they differ.
    pub(crate) fn constructor_test(&mut self, read: &Expr, class: &Expr) -> Option<(usize, TypeId)> {
        let member = crate::optional_chains::property_read(crate::flow::unparenthesized(read))?;
        let is_constructor = match &member.prop {
            MemberProp::Ident(name) => &*name.sym == "constructor",
            MemberProp::Computed(key) => {
                matches!(key.expr.as_ref(), Expr::Lit(Lit::Str(name)) if name.value.to_string_lossy() == "constructor")
            }
            MemberProp::PrivateName(_) => false,
        };
        if !is_constructor {
            return None;
        }
        let (symbol, ty) = self.reference(&member.obj)?;
        if ty == well_known::ERROR || ty == well_known::UNKNOWN {
            return None;
        }
        let made = self.made_by(class)?;
        let class = self.class_of(made);
        let members: Vec<TypeId> = self.types.members(ty);
        let kept: Vec<TypeId> = members
            .into_iter()
            .filter(|member| match self.class_of(*member) {
                Some(own) => Some(own) == class,
                None => class.is_none() && self.assignable(*member, made),
            })
            .collect();
        Some((symbol, self.types.union(&kept)))
    }

    /// The type of the values `class` makes, as their `constructor` tells: that of the primitive for its wrapper.
    fn made_by(&mut self, class: &Expr) -> Option<TypeId> {
        if let Expr::Ident(name) = class
            && self.lookup(&name.sym).is_none()
        {
            return match &*name.sym {
                "Number" => Some(well_known::NUMBER),
                "String" => Some(well_known::STRING),
                "Boolean" => Some(well_known::BOOLEAN),
                "Symbol" => Some(well_known::SYMBOL),
                "BigInt" => Some(well_known::BIGINT),
                "Array" => Some(self.types.intern(Type::Array { element: well_known::ERROR, readonly: false })),
                "Object" | "Function" => None,
                _ => self.tested_instance(class),
            };
        }
        self.tested_instance(class).filter(|made| *made != well_known::ERROR)
    }

    /// The class whose instances are of type `ty`.
    pub(crate) fn class_of(&mut self, ty: TypeId) -> Option<u32> {
        let expanded = self.types.expand(ty);
        if let Some(found) = self.classes.iter().position(|class| class.instance == ty || class.instance == expanded) {
            return u32::try_from(found).ok();
        }
        self.tagged_class(expanded)
    }
}
