//! Unions and intersections (007 T015, FR-001, FR-003): narrowing by a discriminant property (`x.kind === "a"`, and
//! the clauses of a `switch` on it), exhaustive `switch`es that leave every path, intersections of object types, and
//! object literals checked against a discriminated union by the member their discriminant selects.

use rtc_swc::ast::{Expr, Lit, MemberProp, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::codes;
use crate::flow::Fact;
use crate::intern::{Property, Type, TypeId, well_known};
use crate::optional_chains::{is_chain, property_read};

impl Checker {
    /// `name.key === value` (or `!==` when not `equal`): the members of the name's union whose property `key` may
    /// hold `value`, or those whose property is not that one value.
    pub(crate) fn discriminant_fact(&mut self, member: &Expr, value: TypeId, equal: bool) -> Option<Fact> {
        self.clause_fact(member, &[value], !equal)
    }

    /// What a `switch` clause tells: about its discriminant, and about the object whose property a `const`
    /// discriminant stands for (`const { kind } = obj; switch (kind)`).
    pub(crate) fn switch_facts(&mut self, discriminant: &Expr, values: &[TypeId], default: bool) -> Vec<Fact> {
        let mut facts: Vec<Fact> = self.clause_fact(discriminant, values, default).into_iter().collect();
        if let Some(read) = self.alias_of(discriminant, false).filter(|init| property_read(init).is_some()) {
            facts.extend(self.clause_fact(&read, values, default));
        }
        facts
    }

    /// What a `switch` clause tells about its discriminant, `name.key` or `name`: in a clause of the `values`, the
    /// members that may hold one of them; in the `default` clause, the members that hold none of them.
    pub(crate) fn clause_fact(&mut self, discriminant: &Expr, values: &[TypeId], default: bool) -> Option<Fact> {
        // The object may be a name, a property read (`a.b.kind`) or `this`.
        let (object, key) = match property_read(discriminant) {
            Some(member) => match &member.prop {
                MemberProp::Ident(key) => (member.obj.as_ref(), Some(key.sym.to_string())),
                _ => return None,
            },
            None => (crate::flow::unparenthesized(discriminant), None),
        };
        let chain = is_chain(discriminant);
        let (symbol, ty) = self.reference(object)?;
        let ty = self.types.expand(ty);
        if !matches!(self.types.get(ty), Type::Union(_)) {
            return None;
        }
        let mut kept = Vec::new();
        for candidate in self.types.members(ty) {
            let held = match &key {
                Some(key) => {
                    // A chain gives `undefined` for an object that is not there.
                    let absent = candidate == well_known::NULL || candidate == well_known::UNDEFINED;
                    let read = if chain && absent { Some(candidate) } else { self.property(candidate, key) };
                    let Some(property) = read.map(|ty| if absent { well_known::UNDEFINED } else { ty }) else {
                        kept.push(candidate);
                        continue;
                    };
                    property
                }
                None => candidate,
            };
            let keep = if default {
                !values.contains(&held)
            } else {
                values.iter().any(|v| self.types.members(held).contains(v) || self.assignable(*v, held))
            };
            if keep {
                kept.push(candidate);
            }
        }
        Some((symbol, self.types.union(&kept)))
    }

    /// Whether a `switch` leaves on every path because its clauses cover every value of its discriminant, a union
    /// of literal types, and each clause leaves.
    pub(crate) fn exhaustive_switch(&self, switch: &rtc_swc::ast::SwitchStmt) -> bool {
        if switch.cases.iter().any(|c| c.test.is_none()) {
            return false;
        }
        let Some(ty) = self.ir.type_of(self.file, &switch.discriminant) else { return false };
        let covered: Vec<TypeId> = switch
            .cases
            .iter()
            .filter_map(|c| c.test.as_deref())
            .filter_map(|t| self.ir.type_of(self.file, t))
            .collect();
        // `boolean` is `true | false` here; `null`, `undefined` and enum members are single values too.
        let members: Vec<TypeId> = self
            .types
            .members(ty)
            .into_iter()
            .flat_map(|m| if m == well_known::BOOLEAN { vec![well_known::TRUE, well_known::FALSE] } else { vec![m] })
            .collect();
        let all_literal = members.iter().all(|m| {
            matches!(
                self.types.get(*m),
                Type::StringLiteral(_)
                    | Type::NumberLiteral(_)
                    | Type::BooleanLiteral(_)
                    | Type::EnumMember { .. }
                    | Type::Null
                    | Type::Undefined
            )
        });
        let last_leaves = switch.cases.last().is_some_and(|c| c.cons.iter().any(crate::check_decl::always_leaves));
        let each_leaves =
            switch.cases.iter().all(|c| c.cons.is_empty() || c.cons.iter().any(crate::check_decl::always_leaves));
        all_literal && members.iter().all(|m| covered.contains(m)) && last_leaves && each_leaves
    }

    /// The type of `A & B`: the properties and call signatures of object members together; any other intersection
    /// reads as the error type. `this` in the members of one is the intersection.
    pub(crate) fn intersection(&mut self, members: &[TypeId]) -> TypeId {
        let members: Vec<TypeId> = members.iter().map(|m| self.opened(*m)).collect();
        if members.iter().any(|m| self.declared.open_types.contains_key(m)) {
            return self.open_intersection(&members);
        }
        self.joined(&members)
    }

    /// The members of the object types `members` together.
    pub(crate) fn joined(&mut self, members: &[TypeId]) -> TypeId {
        let mut properties: Vec<Property> = Vec::new();
        let mut calls = Vec::new();
        for member in members {
            match self.types.get(*member).clone() {
                Type::Object { calls: own_calls, .. } => {
                    for property in self.types.declared_properties(*member) {
                        properties.retain(|p| p.name != property.name);
                        properties.push(property);
                    }
                    calls.extend(own_calls);
                }
                _ => return well_known::ERROR,
            }
        }
        self.types.object(properties, calls)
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
            Expr::Lit(lit @ (Lit::Str(_) | Lit::Num(_) | Lit::Bool(_))) => self.literal_type(lit),
            Expr::Ident(ident) => self.symbols[self.lookup(&ident.sym)?].ty,
            _ => return None,
        };
        self.is_literal(ty).then_some((key, span, ty))
    }

    fn is_literal(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BooleanLiteral(_))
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
            let is_discriminant = discriminants.iter().all(|d| {
                d.is_some_and(|d| {
                    self.types.members(d).iter().all(|m| {
                        matches!(
                            self.types.get(*m),
                            Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BooleanLiteral(_)
                        )
                    })
                })
            });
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

    /// Checks an object literal against the member of a discriminated union its discriminant selects; whether the
    /// union has a discriminant the literal sets.
    pub(crate) fn against_discriminated(
        &mut self,
        expr: &Expr,
        object: &ObjectLit,
        target: TypeId,
        at: rtc_swc::common::Span,
        argument: bool,
    ) -> bool {
        let Some(member) = self.discriminated(object, target) else { return false };
        if member == well_known::ERROR {
            self.check_expr(expr, Some(target));
        } else {
            self.check_against(expr, member, at, argument);
        }
        self.ir.expression(self.file, expr, target);
        true
    }
}
