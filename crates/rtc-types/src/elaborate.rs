//! Where a value that does not fit its target is wrong (007 T005): the official compiler puts the error on the part of
//! a literal or on the value an arrow returns when that part alone explains it.

use rtc_swc::ast::{ArrowFunctionBody, Expr, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};

/// A part of a value that does not fit: its type, the type expected there and where it is.
type Misfit = (TypeId, TypeId, Span);

impl Checker {
    /// The parts of `expr`, a value of type `source`, that keep it out of `target`; none when no part alone does.
    pub(crate) fn misfits(&mut self, expr: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        // What a type parameter's property is depends on its type argument: the whole value is wrong.
        if matches!(self.types.get(target), Type::Param(_) | Type::Utility { .. }) {
            return Vec::new();
        }
        match expr {
            Expr::Paren(paren) => self.misfits(&paren.expr, source, target),
            Expr::Arrow(arrow) => match arrow.body.as_ref() {
                ArrowFunctionBody::Expr(body) if arrow.params.iter().all(crate::generics::untyped) => {
                    self.returned_misfits(body, source, target)
                }
                _ => Vec::new(),
            },
            Expr::Object(object) => {
                let mut found = Vec::new();
                for prop in &object.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::KeyValue(kv) = prop.as_ref() else { continue };
                    let Some(name) = prop_name(&kv.key) else { continue };
                    let (Some(own), Some(wanted)) = (self.own_property(source, &name), self.property(target, &name))
                    else {
                        continue;
                    };
                    found.extend(self.part_misfits(&kv.value, own, wanted, kv.key.span()));
                }
                found
            }
            _ => Vec::new(),
        }
    }

    /// The misfits of a part of a value: those inside it, or the part itself at `at`.
    fn part_misfits(&mut self, part: &Expr, source: TypeId, target: TypeId, at: Span) -> Vec<Misfit> {
        if self.assignable(source, target) {
            return Vec::new();
        }
        let inner = self.misfits(part, source, target);
        if inner.is_empty() { vec![(source, target, at)] } else { inner }
    }

    /// The misfit of an arrow's returned expression, when what it returns is what does not fit.
    fn returned_misfits(&mut self, body: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        let (Some(own), Some(wanted)) = (self.only_signature(source), self.only_signature(target)) else {
            return Vec::new();
        };
        if wanted.ret == well_known::VOID || !wanted.type_params.is_empty() {
            return Vec::new();
        }
        self.part_misfits(body, own.ret, wanted.ret, body.span())
    }

    /// The one call signature of a function type.
    fn only_signature(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.non_null(ty);
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Object { calls, .. } if calls.len() == 1 => calls.first().cloned(),
            _ => None,
        }
    }

    /// The object type of union `target` that shares the most properties with the object `source`: the official
    /// compiler compares them property by property.
    fn closest_member(&mut self, source: TypeId, target: TypeId) -> Option<TypeId> {
        let Type::Object { properties, .. } = self.types.get(source).clone() else { return None };
        let mut best: Option<(usize, TypeId)> = None;
        for member in self.types.members(target) {
            let member = self.types.expand(member);
            let shared = properties.iter().filter(|p| self.own_property(member, &p.name).is_some()).count();
            if best.is_none_or(|(most, _)| shared > most) {
                best = Some((shared, member));
            }
        }
        best.filter(|(shared, _)| *shared > 0).map(|(_, member)| member)
    }

    /// Reports the properties of `object`, of type `ty`, that keep it out of union `target`; whether some did. A
    /// property that every member has is compared with all of them, any other with the closest member's.
    pub(crate) fn elaborate_in_union(&mut self, object: &ObjectLit, ty: TypeId, target: TypeId) -> bool {
        if !matches!(self.types.get(target), Type::Union(_)) {
            return false;
        }
        let Some(closest) = self.closest_member(ty, target) else { return false };
        let reported = self.diagnostics.len();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((name, at)) = named_key(prop) else { continue };
            let members: Vec<TypeId> = self.types.members(target).into_iter().map(|m| self.types.expand(m)).collect();
            let everywhere: Option<Vec<TypeId>> = members.iter().map(|m| self.own_property(*m, &name)).collect();
            let wanted = match everywhere {
                Some(types) => Some(self.types.union(&types)),
                None => self.own_property(closest, &name),
            };
            let (Some(wanted), Some(own)) = (wanted, self.own_property(ty, &name)) else { continue };
            if self.assignable(own, wanted) {
                continue;
            }
            if let Prop::KeyValue(kv) = prop.as_ref() {
                self.check_against(&kv.value, wanted, at, false);
            } else {
                let message = self.not_assignable(own, wanted, false);
                self.report(codes::NOT_ASSIGNABLE, at, message);
            }
        }
        self.diagnostics.len() > reported
    }

    /// TS2353 at the first property of `object` that no member of union `target` has, when each member is an object
    /// that says what properties it takes; whether there is one.
    pub(crate) fn excess_in_union(&mut self, object: &ObjectLit, target: TypeId) -> bool {
        let Type::Union(members) = self.types.get(target).clone() else { return false };
        let mut objects = Vec::new();
        for member in members {
            let member = self.types.expand(member);
            match self.types.get(member) {
                Type::Object { properties, calls } if calls.is_empty() && !properties.is_empty() => {
                    if properties.iter().any(|p| crate::library::is_hidden(&p.name)) {
                        return false;
                    }
                    objects.push(member);
                }
                _ if self.is_primitive(member) => {}
                _ => return false,
            }
        }
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((name, at)) = named_key(prop) else { continue };
            if objects.iter().all(|member| self.property(*member, &name).is_none()) && !objects.is_empty() {
                let shown = self.types.display(target);
                let message = format!(
                    "Object literal may only specify known properties, and '{name}' does not exist in type '{shown}'."
                );
                self.report(codes::EXCESS_PROPERTY, at, message);
                return true;
            }
        }
        false
    }
}

/// The written name of a property and the place of its key.
fn named_key(prop: &Prop) -> Option<(String, Span)> {
    let key = match prop {
        Prop::Shorthand(ident) => return Some((ident.sym.to_string(), ident.span)),
        Prop::KeyValue(kv) => &kv.key,
        Prop::Method(method) => &method.key,
        Prop::Getter(getter) => &getter.key,
        Prop::Setter(setter) => &setter.key,
        Prop::Assign(_) => return None,
    };
    prop_name(key).map(|name| (name, key.span()))
}
