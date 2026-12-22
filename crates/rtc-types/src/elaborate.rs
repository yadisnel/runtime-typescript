//! Where a value that does not fit is reported (007 FR-001): inside a function whose body is an expression, at what it
//! returns, and inside an object literal, at the property of the closest member of a union.

use rtc_swc::ast::{ArrowExpr, ArrowFunctionBody, Expr, ObjectLit, Pat, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};

impl Checker {
    /// Reports what `arrow`, of type `ty`, returns when that is what keeps it out of `target`; whether it did. The
    /// official compiler looks inside an arrow without annotated parameters whose body is an expression.
    pub(crate) fn elaborate_arrow(&mut self, arrow: &ArrowExpr, ty: TypeId, target: TypeId) -> bool {
        let ArrowFunctionBody::Expr(body) = arrow.body.as_ref() else { return false };
        let annotated = |pat: &Pat| match pat {
            Pat::Ident(binding) => binding.type_ann.is_some(),
            Pat::Assign(_) | Pat::Object(_) | Pat::Array(_) => true,
            _ => false,
        };
        if arrow.params.iter().any(annotated) || arrow.is_async {
            return false;
        }
        let (Some(own), Some(wanted)) = (self.first_signature(ty), self.first_signature(target)) else { return false };
        if wanted.ret == well_known::VOID || !wanted.type_params.is_empty() || self.assignable(own.ret, wanted.ret) {
            return false;
        }
        let reported = self.diagnostics.len();
        if matches!(crate::flow::unparenthesized(body), Expr::Object(_) | Expr::Array(_) | Expr::Arrow(_)) {
            self.check_returned_literal(arrow, body, &own, wanted.ret);
        }
        if self.diagnostics.len() == reported {
            let message = self.not_assignable(own.ret, wanted.ret, false);
            self.report(codes::NOT_ASSIGNABLE, body.span(), message);
        }
        true
    }

    /// Checks the literal an arrow returns part by part, among the arrow's parameters.
    fn check_returned_literal(&mut self, arrow: &ArrowExpr, body: &Expr, own: &Signature, wanted: TypeId) {
        self.push_scope();
        for (pat, param) in arrow.params.iter().zip(&own.params) {
            if let Pat::Ident(binding) = pat {
                let index = self.declare(&binding.id.sym, param.ty, SymbolKind::Parameter, binding.id.span);
                self.symbols[index].reached = true;
                self.mark_assigned(index);
            }
        }
        self.check_against(body, wanted, body.span(), false);
        self.pop_scope();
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
    crate::classes::prop_name(key).map(|name| (name, key.span()))
}
