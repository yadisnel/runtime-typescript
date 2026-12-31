//! Unions and intersections: narrowing by a discriminant property (`x.kind === "a"`, and
//! the clauses of a `switch` on it), exhaustive `switch`es that leave every path, intersections of object types, and
//! object literals checked against a discriminated union by the member their discriminant selects.

use rtc_swc::ast::{Expr, Lit, MemberProp, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::codes;
use crate::flow::Fact;
use crate::intern::{Type, TypeId, well_known};
use crate::optional_chains::{is_chain, property_read};

impl Checker {
    /// `name.key === value` (or `!==` when not `equal`): the members of the name's union whose property `key` may
    /// hold one of `values`, or those whose property is none of them.
    pub(crate) fn discriminant_fact(&mut self, member: &Expr, values: &[TypeId], equal: bool) -> Option<Fact> {
        if equal { self.clause_fact(member, values, None) } else { self.clause_fact(member, &[], Some(values)) }
    }

    /// `name.key` as a condition: the members of the name's union whose property `key` may be truthy (or falsy), when the
    /// property is a literal, `undefined` or `null` in one of them.
    pub(crate) fn truth_of_property(&mut self, read: &Expr, truthy: bool) -> Option<Fact> {
        let member = property_read(read)?;
        let key = match &member.prop {
            MemberProp::Ident(key) => key.sym.to_string(),
            MemberProp::Computed(key) => self.steady_key(&key.expr)?,
            MemberProp::PrivateName(_) => return None,
        };
        let (symbol, ty) = self.reference(&member.obj)?;
        // A name of the library may stand for a union: `IteratorResult<T, TReturn>`.
        let opened = self.opened(ty);
        let ty = self.types.expand(opened);
        let members = self.types.members(ty);
        // The declared type tells whether the property tells its members apart, also once one of them is left.
        let declared = self.opened(self.symbols[symbol].ty);
        let declared = self.types.expand(declared);
        let whole = if matches!(self.types.get(declared), Type::Union(_)) { declared } else { ty };
        if !self.tells_apart(whole, &key) {
            return None;
        }
        let mut held = Vec::new();
        for candidate in members.iter().filter(|m| **m != well_known::NULL && **m != well_known::UNDEFINED) {
            held.push((*candidate, self.property(*candidate, &key)?));
        }
        let mut kept: Vec<TypeId> = Vec::new();
        for (candidate, ty) in held {
            let parts: Vec<TypeId> = self.types.members(ty).into_iter().map(|part| self.types.expand(part)).collect();
            if parts.iter().any(|part| crate::flow::truthiness(&self.types, *part) != Some(!truthy)) {
                kept.push(candidate);
            }
        }
        // An object that is not there gives nothing, which is falsy.
        if !truthy && is_chain(read) {
            kept.extend(members.into_iter().filter(|m| *m == well_known::NULL || *m == well_known::UNDEFINED));
        }
        Some((symbol, self.types.union(&kept)))
    }

    /// Whether the objects of the union `ty` differ in the type of their property `key`, which is a value in one of them.
    fn tells_apart(&mut self, ty: TypeId, key: &str) -> bool {
        let objects = self.types.members(ty).into_iter();
        let objects = objects.filter(|m| *m != well_known::NULL && *m != well_known::UNDEFINED);
        let held: Vec<TypeId> = objects.filter_map(|object| self.property(object, key)).collect();
        let is_value = |part: TypeId| part == well_known::BOOLEAN || self.is_unit(part);
        held.iter().any(|ty| *ty != held[0]) && held.iter().any(|ty| self.types.members(*ty).into_iter().any(is_value))
    }

    /// What a `switch` clause tells: about its discriminant, and about the object whose property a `const`
    /// discriminant stands for (`const { kind } = obj; switch (kind)`).
    pub(crate) fn switch_facts(&mut self, discriminant: &Expr, own: &[TypeId], all: Option<&[TypeId]>) -> Vec<Fact> {
        let mut facts: Vec<Fact> = self.clause_fact(discriminant, own, all).into_iter().collect();
        // A property is a place of its own, which holds one of the values too.
        if property_read(discriminant).is_some()
            && let Some((symbol, ty)) = self.reference(discriminant)
        {
            facts.push((symbol, self.chosen(ty, (None, false), own, all)));
        }
        if let Some(read) = self.alias_of(discriminant).filter(|init| property_read(init).is_some()) {
            facts.extend(self.clause_fact(&read, own, all));
        }
        facts
    }

    /// What a `switch` clause tells about its discriminant, `name.key` or `name`: the members that may hold one of
    /// the values `own` of the clause and, for the `default`, those that hold none of `all` the values.
    fn clause_fact(&mut self, discriminant: &Expr, own: &[TypeId], all: Option<&[TypeId]>) -> Option<Fact> {
        // The object may be a name, a property read (`a.b.kind`, `a["kind"]`) or `this`.
        let (object, key) = match property_read(discriminant) {
            Some(member) => match &member.prop {
                MemberProp::Ident(key) => (member.obj.as_ref(), Some(key.sym.to_string())),
                MemberProp::Computed(key) => (member.obj.as_ref(), Some(self.steady_key(&key.expr)?)),
                MemberProp::PrivateName(_) => return None,
            },
            None => (crate::flow::unparenthesized(discriminant), None),
        };
        let chain = is_chain(discriminant);
        let (symbol, ty) = self.reference(object)?;
        let ty = self.types.expand(ty);
        let kept = self.chosen(ty, (key.as_deref(), chain), own, all);
        // A name declared with a single type is not told by its property.
        let declared = self.opened(self.symbols[symbol].ty);
        let there = |ty: &TypeId| *ty != well_known::NULL && *ty != well_known::UNDEFINED;
        let objects: Vec<TypeId> = self.types.members(declared).into_iter().filter(there).collect();
        let is_single = key.is_some() && matches!(objects[..], [only] if self.choices(only).len() == 1);
        (!is_single || kept != well_known::NEVER).then_some((symbol, kept))
    }

    /// The members of `ty` that may be one of `own` or, for a `default`, none of `all`, or whose property may.
    fn chosen(&mut self, ty: TypeId, place: (Option<&str>, bool), own: &[TypeId], all: Option<&[TypeId]>) -> TypeId {
        let mut kept = Vec::new();
        for member in self.types.members(ty) {
            if place.0.is_none()
                && all.is_none()
                && let Some(literals) = self.literals_among(member, own)
            {
                kept.extend(literals);
                continue;
            }
            // A type parameter is one of the members of its constraint.
            let choices = self.choices(member);
            let mut chosen = Vec::new();
            for choice in &choices {
                if self.may_hold(*choice, place, own, all) {
                    chosen.push(*choice);
                }
            }
            if chosen.len() == choices.len() {
                kept.push(member);
            } else if member == well_known::BOOLEAN {
                kept.extend(chosen);
            } else if !chosen.is_empty() {
                let chosen = self.types.union(&chosen);
                kept.push(self.types.intersect(&[member, chosen]));
            }
        }
        self.types.union(&kept)
    }

    /// The literals among `own` that a `string`, a `number` or a `bigint` is one of; none when it may be any other value.
    fn literals_among(&self, member: TypeId, own: &[TypeId]) -> Option<Vec<TypeId>> {
        let kind_of = |ty: TypeId| match self.types.get(ty) {
            Type::StringLiteral(_) => well_known::STRING,
            Type::NumberLiteral(_) => well_known::NUMBER,
            Type::BigIntLiteral(_) => well_known::BIGINT,
            _ => ty,
        };
        let is_plain = [well_known::STRING, well_known::NUMBER, well_known::BIGINT].contains(&member);
        let are_literals = own.iter().all(|value| kind_of(*value) != *value);
        (is_plain && are_literals).then(|| own.iter().copied().filter(|value| kind_of(*value) == member).collect())
    }

    /// The types a member of a union is one of: itself, or those of the constraint of a type parameter.
    fn choices(&mut self, member: TypeId) -> Vec<TypeId> {
        if member == well_known::BOOLEAN {
            return vec![well_known::TRUE, well_known::FALSE];
        }
        let open = self.types.conjuncts(member).iter().any(|part| matches!(self.types.get(*part), Type::Param(_)));
        if !open {
            return vec![member];
        }
        let conjuncts = self.types.conjuncts(member);
        let known = self.types.constrained(&conjuncts);
        let known = self.types.expand(known);
        self.types.members(known)
    }

    /// Whether the value a `switch` compares may be one of `own`, or none of `all`, when it is, or is the property
    /// `key` of, a `candidate`; `chain` for a property read that stops at an object that is not there.
    fn may_hold(
        &mut self,
        candidate: TypeId,
        (key, chain): (Option<&str>, bool),
        own: &[TypeId],
        all: Option<&[TypeId]>,
    ) -> bool {
        let absent = candidate == well_known::NULL || candidate == well_known::UNDEFINED;
        let held = match key {
            None => Some(candidate),
            // A chain gives `undefined` for an object that is not there, which a `default` leaves as it is.
            Some(_) if chain && absent => return all.is_some() || own.contains(&well_known::UNDEFINED),
            Some(key) => self.property(candidate, key),
        };
        let Some(held) = held else { return true };
        // An object whose property has no value is none.
        if held == well_known::NEVER {
            return false;
        }
        let members = self.types.members(held);
        // A union of single values that are all among them holds no other one.
        let is_other = all.is_some_and(|all| {
            members.iter().any(|m| !self.is_unit(*m) || !all.iter().any(|value| self.same_value(*value, *m)))
        });
        is_other || own.iter().any(|value| members.iter().any(|m| self.same_value(*value, *m)))
    }

    /// Whether the single value `value` may be one of `member`, no union: `undefined` and `null` are only themselves.
    fn same_value(&mut self, value: TypeId, member: TypeId) -> bool {
        let is_nullish = |ty: TypeId| ty == well_known::NULL || ty == well_known::UNDEFINED;
        if is_nullish(value) || is_nullish(member) {
            return self.assignable(value, member);
        }
        self.comparable(value, member)
    }

    /// Whether `covered` has every value of `discriminant`, a union of types with one value each.
    pub(crate) fn covers_units(&self, discriminant: TypeId, covered: &[TypeId]) -> bool {
        // `boolean` is `true | false` here; `null`, `undefined` and enum members are single values too.
        self.types.members(discriminant).into_iter().all(|member| match self.types.get(member) {
            Type::Boolean => covered.contains(&well_known::TRUE) && covered.contains(&well_known::FALSE),
            Type::StringLiteral(_)
            | Type::NumberLiteral(_)
            | Type::BigIntLiteral(_)
            | Type::BooleanLiteral(_)
            | Type::EnumMember { .. }
            | Type::Null
            | Type::Undefined => covered.contains(&member),
            _ => false,
        })
    }

    /// The type of `A & B`. `this` in the members of one is the intersection.
    pub(crate) fn intersection(&mut self, members: &[TypeId]) -> TypeId {
        let members: Vec<TypeId> = members.iter().map(|m| self.opened(*m)).collect();
        let is_object = |m: &TypeId| matches!(self.types.get(*m), Type::Object { .. });
        if members.iter().any(|m| self.declared.open_types.contains_key(m)) && members.iter().all(is_object) {
            return self.open_intersection(&members);
        }
        self.types.intersect(&members)
    }

    /// The key and the literal type of a property that may select a member of a discriminated union: a literal
    /// value, or a name (`{ kind }`, `{ kind: tag }`) bound to a literal type.
    fn discriminant_value(&mut self, prop: &Prop) -> Option<(String, rtc_swc::common::Span, TypeId)> {
        let (key, span, value) = match prop {
            Prop::KeyValue(kv) => (crate::classes::prop_name(&kv.key)?, kv.key.span(), kv.value.as_ref()),
            Prop::Shorthand(ident) => {
                let ty = self.symbols[self.lookup(&ident.sym)?].ty;
                return self.is_literal(ty).then(|| (ident.sym.to_string(), ident.span, ty));
            }
            _ => return None,
        };
        let ty = match value {
            Expr::Lit(lit @ (Lit::Str(_) | Lit::Num(_) | Lit::BigInt(_) | Lit::Bool(_))) => self.literal_type(lit),
            Expr::Ident(ident) => self.symbols[self.lookup(&ident.sym)?].ty,
            _ => return None,
        };
        self.is_literal(ty).then_some((key, span, ty))
    }

    fn is_literal(&self, ty: TypeId) -> bool {
        matches!(
            self.types.get(ty),
            Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BigIntLiteral(_) | Type::BooleanLiteral(_)
        )
    }

    /// An object literal against a discriminated union: the member its discriminant selects, or TS2322 at the
    /// discriminant's key when its value selects none. `None` when the union has no discriminant the literal sets.
    pub(crate) fn discriminated(&mut self, object: &ObjectLit, union: TypeId) -> Option<TypeId> {
        let union = self.opened(union);
        let members: Vec<TypeId> = self.types.members(union).into_iter().map(|m| self.types.expand(m)).collect();
        if !members.iter().all(|m| matches!(self.types.get(*m), Type::Object { .. })) {
            return None;
        }
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((key, key_span, value)) = self.discriminant_value(prop) else { continue };
            let discriminants: Vec<Option<TypeId>> = members.iter().map(|m| self.property(*m, &key)).collect();
            let is_discriminant = discriminants
                .iter()
                .all(|d| d.is_some_and(|d| self.types.members(d).iter().all(|m| self.is_literal(*m))));
            if !is_discriminant {
                continue;
            }
            if let Some(i) =
                discriminants.iter().position(|d| d.is_some_and(|d| self.types.members(d).contains(&value)))
            {
                return Some(members[i]);
            }
            let all: Vec<TypeId> = discriminants.into_iter().flatten().collect();
            let wanted = self.types.union(&all);
            let (shown, target) = (self.types.display(value), self.types.display(wanted));
            let message = format!("Type '{shown}' is not assignable to type '{target}'.");
            self.report(codes::NOT_ASSIGNABLE, key_span, message);
            return Some(well_known::ERROR);
        }
        None
    }

    /// Checks an object literal against the member of a discriminated union its discriminant selects, and gives
    /// that member: none when the union has no discriminant that the literal sets.
    pub(crate) fn against_discriminated(
        &mut self,
        expr: &Expr,
        object: &ObjectLit,
        target: TypeId,
        at: rtc_swc::common::Span,
        argument: bool,
    ) -> Option<TypeId> {
        let member = self.discriminated(object, target)?;
        if member == well_known::ERROR {
            self.check_expr(expr, Some(target));
        } else {
            let reported = self.diagnostics.len();
            self.check_against(expr, member, at, argument);
            if self.diagnostics.len() > reported {
                self.report_apart((expr, object), (member, target), (at, argument), reported);
            }
        }
        self.ir.expression(self.file, expr, target);
        Some(if member == well_known::ERROR { target } else { member })
    }

    /// The errors from `reported` on of an object literal against the `member` of a union its discriminant selects: one
    /// at the whole literal when each property fits the union's property and only together they do not.
    fn report_apart(
        &mut self,
        (expr, object): (&Expr, &ObjectLit),
        (member, target): (TypeId, TypeId),
        (at, argument): (rtc_swc::common::Span, bool),
        reported: usize,
    ) {
        let found = self.diagnostics.split_off(reported);
        let ty = self.check_expr(expr, Some(member));
        // The second check only gives the type of the literal.
        drop(self.diagnostics.split_off(reported));
        if !self.fits_apart(object, ty, member, target) {
            self.diagnostics.extend(found);
            return;
        }
        let is_misfit = |code: &str| [codes::NOT_ASSIGNABLE, codes::EXCESS_PROPERTY].contains(&code);
        self.diagnostics.extend(found.into_iter().filter(|error| !is_misfit(error.code)));
        self.report_not_fitting(ty, target, at, argument);
    }

    /// Whether some property of `object`, of type `ty`, does not fit `member` and every one fits what the members of
    /// union `target` give it.
    fn fits_apart(&mut self, object: &ObjectLit, ty: TypeId, member: TypeId, target: TypeId) -> bool {
        let members = self.types.members(target);
        let mut is_misfit = false;
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((name, _)) = crate::elaborate::named_key(prop) else { continue };
            let (Some(own), Some(wanted)) = (self.own_property(ty, &name), self.own_property(member, &name)) else {
                continue;
            };
            if self.assignable(own, wanted) {
                continue;
            }
            let everywhere: Option<Vec<TypeId>> = members.iter().map(|m| self.own_property(*m, &name)).collect();
            let Some(everywhere) = everywhere else { return false };
            let any = self.types.union(&everywhere);
            if !self.assignable(own, any) {
                return false;
            }
            is_misfit = true;
        }
        is_misfit
    }
}
