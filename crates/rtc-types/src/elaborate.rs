//! Where a value that does not fit its target is wrong (007 T005): the official compiler puts the error on the part of
//! a literal or on the value an arrow returns when that part alone explains it.

use rtc_swc::ast::{ArrayLit, ArrowFunctionBody, Expr, ExprOrSpread, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{NUMBER_INDEX_KEY, Signature, Type, TypeId, well_known};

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
            Expr::Object(object) => self.property_misfits(object, source, target),
            _ => Vec::new(),
        }
    }

    /// The properties of an object literal that do not fit those of `target`.
    fn property_misfits(&mut self, object: &ObjectLit, source: TypeId, target: TypeId) -> Vec<Misfit> {
        let closest = self.closest_member(source, target);
        let members = self.types.members(target);
        let mut found = Vec::new();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let (key, value) = match prop.as_ref() {
                Prop::KeyValue(kv) => (&kv.key, Some(kv.value.as_ref())),
                Prop::Method(method) => (&method.key, None),
                _ => continue,
            };
            let Some(name) = prop_name(key) else { continue };
            let (Some(own), Some(wanted)) =
                (self.own_property(source, &name), self.wanted_of(&members, closest, &name))
            else {
                continue;
            };
            match value {
                Some(value) => found.extend(self.part_misfits(value, own, wanted, key.span())),
                None if !self.assignable(own, wanted) => found.push((own, wanted, key.span())),
                None => {}
            }
        }
        found
    }

    /// What a target asks of property `name`: what its members give it when all have it, otherwise what the closest does.
    fn wanted_of(&mut self, members: &[TypeId], closest: TypeId, name: &str) -> Option<TypeId> {
        let given: Option<Vec<TypeId>> = members.iter().map(|m| self.property(*m, name)).collect();
        match given {
            Some(types) => Some(self.types.union(&types)),
            None => self.property(closest, name),
        }
    }

    /// The member of a union a value is most like, whose parts explain the error: for an object literal the first that
    /// is no array when one is, otherwise the one that shares the most properties with it.
    fn closest_member(&mut self, source: TypeId, target: TypeId) -> TypeId {
        let Type::Union(members) = self.types.get(target).clone() else { return target };
        let expanded: Vec<TypeId> = members.iter().map(|m| self.types.expand(*m)).collect();
        if expanded.iter().any(|m| self.is_array_like(*m)) {
            return expanded.into_iter().find(|m| !self.is_array_like(*m)).unwrap_or(target);
        }
        let Type::Object { properties, .. } = self.types.get(source).clone() else { return target };
        let shared = |checker: &Self, member: TypeId| {
            properties.iter().filter(|p| checker.own_property(member, &p.name).is_some()).count()
        };
        let mut best = (0, target);
        for member in expanded {
            let count = shared(self, member);
            if count > 0 && count >= best.0 {
                best = (count, member);
            }
        }
        best.1
    }

    /// Whether a type is an array, a tuple or an interface that extends one.
    pub(crate) fn is_array_like(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            Type::Array { .. } | Type::Tuple { .. } => true,
            Type::Object { .. } => {
                self.own_property(ty, NUMBER_INDEX_KEY).is_some() && self.own_property(ty, "concat").is_some()
            }
            _ => false,
        }
    }

    /// The one array type of a union whose other members no array fits.
    fn only_array(&mut self, members: &[TypeId]) -> Option<TypeId> {
        let expanded: Vec<TypeId> = members.iter().map(|m| self.types.expand(*m)).collect();
        let (arrays, others): (Vec<TypeId>, Vec<TypeId>) = expanded.into_iter().partition(|m| self.is_array_like(*m));
        let never_array = |m: &TypeId| match self.types.get(*m) {
            Type::Object { properties, calls } => {
                !calls.is_empty()
                    || properties.iter().any(|p| {
                        let shared = crate::builtins::READONLY_ARRAY_MEMBERS.contains(&p.name.as_str())
                            || crate::builtins::MUTATING_ARRAY_MEMBERS.contains(&p.name.as_str());
                        !p.optional && !shared && !crate::intern::is_signature_key(&p.name)
                    })
            }
            Type::Error | Type::Unknown | Type::Param(_) | Type::Utility { .. } | Type::Instance { .. } => false,
            _ => true,
        };
        match arrays.as_slice() {
            [only] if others.iter().all(never_array) => Some(*only),
            _ => None,
        }
    }

    /// An array literal checked element by element where the target says what each is; `None` when it says nothing and
    /// the literal is checked whole.
    pub(crate) fn array_against(
        &mut self,
        expr: &Expr,
        array: &ArrayLit,
        target: TypeId,
        at: Span,
        argument: bool,
    ) -> Option<TypeId> {
        let plain = array.elems.iter().flatten().all(|e| e.spread.is_none());
        match self.types.get(target).clone() {
            Type::Tuple { elements, .. }
                if plain && array.elems.len() == elements.len() && array.elems.iter().all(Option::is_some) =>
            {
                for (item, element) in array.elems.iter().flatten().zip(&elements) {
                    self.check_against(&item.expr, *element, item.expr.span(), false);
                }
            }
            Type::Array { element, .. } if plain || array.elems.len() > 1 => {
                let items: Vec<&ExprOrSpread> = array.elems.iter().flatten().collect();
                let first_spread = items.iter().position(|item| item.spread.is_some()).unwrap_or(items.len());
                let (before, rest) = items.split_at(first_spread);
                for item in before {
                    self.check_against(&item.expr, element, item.expr.span(), false);
                }
                self.check_after_spread(rest, element);
            }
            // One array type among types no array fits: the literal is checked against it.
            Type::Union(members) => {
                let only = self.only_array(&members)?;
                self.check_against(expr, only, at, argument);
                return Some(only);
            }
            Type::Object { .. } if plain && self.own_property(target, NUMBER_INDEX_KEY).is_some() => {
                return Some(self.array_against_object(expr, array, target, at, argument));
            }
            _ => return None,
        }
        self.ir.expression(self.file, expr, target);
        Some(target)
    }

    /// The elements of an array literal from its first spread on. How many a spread adds is not known, so any of them may
    /// stand at each place: when one does not fit, each place is TS2322, a spread at its dots.
    fn check_after_spread(&mut self, items: &[&ExprOrSpread], target: TypeId) {
        let mut types = Vec::new();
        let mut reported = Vec::new();
        for item in items {
            let before = self.diagnostics.len();
            types.push(if item.spread.is_some() {
                let iterated = self.check_expr(&item.expr, None);
                if self.iterable(iterated) { self.element_of(iterated) } else { well_known::ERROR }
            } else {
                self.check_against(&item.expr, target, item.expr.span(), false)
            });
            reported.push(self.diagnostics.len() > before);
        }
        let any = self.types.union(&types);
        if any == well_known::ERROR || self.assignable(any, target) {
            return;
        }
        let message = self.not_assignable(any, target, false);
        for (item, _) in items.iter().zip(reported).filter(|(_, reported)| !reported) {
            let at = item.spread.unwrap_or_else(|| item.expr.span());
            self.report(crate::codes::NOT_ASSIGNABLE, at, message.clone());
        }
    }

    /// An array literal where an interface that extends an array type is expected: each element against the interface's,
    /// and the array against the rest of it when they fit.
    fn array_against_object(
        &mut self,
        expr: &Expr,
        array: &ArrayLit,
        target: TypeId,
        at: Span,
        argument: bool,
    ) -> TypeId {
        let element = self.own_property(target, NUMBER_INDEX_KEY).unwrap_or(well_known::ERROR);
        let reported = self.diagnostics.len();
        let mut types = Vec::new();
        for item in array.elems.iter().flatten() {
            types.push(self.check_against(&item.expr, element, item.expr.span(), false));
        }
        if self.diagnostics.len() == reported {
            let element = self.types.union(&types);
            let ty = self.types.intern(Type::Array { element, readonly: false });
            if !self.assignable(ty, target) {
                let message = self.not_assignable(ty, target, argument);
                self.report(crate::codes::NOT_ASSIGNABLE, at, message);
            }
        }
        self.ir.expression(self.file, expr, target);
        target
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
}
