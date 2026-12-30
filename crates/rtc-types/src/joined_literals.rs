//! Object literals that end up in one type (007 FR-002): the branches of a conditional, the operands of `||` and `??`,
//! the elements of an array. Each literal takes the properties the others have as optional ones of type `undefined`, so
//! that `(c ? { a: 1 } : { b: 2 }).a` reads a `number` or `undefined`; one that fits the type of a value beside it has
//! that type, so that `options || {}` has the type of `options`. An `[]` has the type of an array beside it: `never[]`
//! is a subtype of any of them.

use rtc_swc::ast::{BinaryOp, Expr, Prop, PropOrSpread};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{Property, Type, TypeId, well_known};

/// An object literal among the values that end up in one type.
struct Literal<'a> {
    expr: &'a Expr,
    ty: TypeId,
    /// Whether it spreads another value, whose properties do not go to the literals beside it.
    spreads: bool,
}

/// Adds to `found` the object literals and the `[]` that `expr` may give.
fn literals<'a>(expr: &'a Expr, found: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Array(array) if array.elems.is_empty() => found.push(expr),
        Expr::Paren(paren) => literals(&paren.expr, found),
        Expr::TsConstAssertion(assertion) => literals(&assertion.expr, found),
        Expr::Object(_) => found.push(expr),
        Expr::Cond(cond) => {
            literals(&cond.cons, found);
            literals(&cond.alt, found);
        }
        Expr::Bin(bin) if matches!(bin.op, BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) => {
            literals(&bin.right, found);
        }
        _ => {}
    }
}

/// Whether the object literal `expr` has an `[]` in a property, or in one of an object literal inside.
fn has_empty(expr: &Expr) -> bool {
    let Expr::Object(object) = expr else { return false };
    object.props.iter().any(|prop| {
        let PropOrSpread::Prop(prop) = prop else { return false };
        let Prop::KeyValue(pair) = &**prop else { return false };
        let mut found = Vec::new();
        literals(&pair.value, &mut found);
        found.into_iter().any(|part| matches!(part, Expr::Array(_)) || has_empty(part))
    })
}

impl Checker {
    /// The types of `values`, which end up in one type, with that of an array among them for each `[]`.
    fn join_empties(&mut self, values: &[(&Expr, TypeId)]) -> Vec<TypeId> {
        let types: Vec<TypeId> = values.iter().map(|(_, ty)| *ty).collect();
        values.iter().map(|value| self.beside_arrays(*value, &types)).collect()
    }

    /// The type of `value` in a union with `types`, which gives an `[]` the type of the first array among them.
    pub(crate) fn beside_arrays(&mut self, (expr, ty): (&Expr, TypeId), types: &[TypeId]) -> TypeId {
        let mut found = Vec::new();
        literals(expr, &mut found);
        if !found.iter().any(|expr| matches!(expr, Expr::Array(_))) {
            return ty;
        }
        let empty = self.types.intern(Type::Array { element: well_known::NEVER, readonly: false });
        let members: Vec<TypeId> = types.iter().flat_map(|ty| self.types.members(*ty)).collect();
        let is_array = |ty: &TypeId| *ty != empty && matches!(self.types.get(*ty), Type::Array { .. });
        let Some(other) = members.into_iter().find(is_array) else { return ty };
        let changed = [(empty, other)];
        self.retype(expr, &changed);
        self.replaced(ty, &changed)
    }

    /// The types of `values`, which end up in one type in the context `expected`, with their literals joined. The
    /// context gives the object literals their type, also to each `[]` inside.
    pub(crate) fn join_types(&mut self, values: &[(&Expr, TypeId)], expected: Option<TypeId>) -> Vec<TypeId> {
        let types = self.join_empties(values);
        if let Some(expected) = expected {
            let types = self.fill_empties(values, types, expected);
            return self.expect_empty(values, types, expected);
        }
        let values: Vec<(&Expr, TypeId)> = values.iter().zip(types).map(|((expr, _), ty)| (*expr, ty)).collect();
        self.join_literals(&values)
    }

    /// `types`, those of `values`, with the object that `expected` asks for in place of the type of each `{}`: every
    /// value but `null` and `undefined` is a `{}`, and a literal is an object without properties.
    fn expect_empty(&mut self, values: &[(&Expr, TypeId)], types: Vec<TypeId>, expected: TypeId) -> Vec<TypeId> {
        let empty = self.empty_object();
        let has_literal = |expr: &Expr| {
            let mut found = Vec::new();
            literals(expr, &mut found);
            found.into_iter().any(|expr| matches!(expr, Expr::Object(object) if object.props.is_empty()))
        };
        let is_other = |(expr, ty): &(&Expr, TypeId)| *ty == empty && !has_literal(expr);
        if !values.iter().any(|(expr, _)| has_literal(expr)) || values.iter().any(is_other) {
            return types;
        }
        let members = self.types.members(expected);
        let asked = members.into_iter().find(|member| {
            let opened = self.types.expand(*member);
            opened != empty && matches!(self.types.get(opened), Type::Object { .. }) && self.assignable(empty, *member)
        });
        let Some(asked) = asked else { return types };
        let changed = [(empty, asked)];
        for (expr, _) in values {
            self.retype(expr, &changed);
        }
        types.into_iter().map(|ty| self.replaced(ty, &changed)).collect()
    }

    /// The `types` of `values` in the context `expected`, with that of the context for each object literal with an `[]`
    /// inside.
    fn fill_empties(&mut self, values: &[(&Expr, TypeId)], types: Vec<TypeId>, expected: TypeId) -> Vec<TypeId> {
        let mut found = Vec::new();
        for (expr, _) in values {
            literals(expr, &mut found);
        }
        found.retain(|expr| has_empty(expr));
        let known: Vec<Literal<'_>> = found.into_iter().filter_map(|expr| self.literal_of_join(expr)).collect();
        if known.is_empty() {
            return types;
        }
        let others = self.types_beside(&[expected], &known);
        let mut changed = Vec::new();
        for literal in &known {
            if let Some(whole) = others.iter().copied().find(|other| self.assignable(literal.ty, *other)) {
                self.retype_parts(literal.expr, whole);
                changed.push((literal.ty, whole));
            }
        }
        for (expr, _) in values {
            self.retype(expr, &changed);
        }
        types.into_iter().map(|ty| self.replaced(ty, &changed)).collect()
    }

    /// The types of `values`, which end up in one type, with the object literals among them joined.
    fn join_literals(&mut self, values: &[(&Expr, TypeId)]) -> Vec<TypeId> {
        let types: Vec<TypeId> = values.iter().map(|(_, ty)| *ty).collect();
        let mut found = Vec::new();
        for (expr, _) in values {
            literals(expr, &mut found);
        }
        let literals: Vec<Literal<'_>> = found.into_iter().filter_map(|expr| self.literal_of_join(expr)).collect();
        if literals.is_empty() || types.contains(&well_known::ERROR) {
            return types;
        }
        let others = self.types_beside(&types, &literals);
        let changed: Vec<(TypeId, TypeId)> =
            literals.iter().map(|literal| (literal.ty, self.joined_literal(literal, &literals, &others))).collect();
        if changed.iter().all(|(before, after)| before == after) {
            return types;
        }
        for (literal, (before, after)) in literals.iter().zip(&changed) {
            if before != after && others.contains(after) {
                self.retype_parts(literal.expr, *after);
            }
        }
        for (expr, _) in values {
            self.retype(expr, &changed);
        }
        types.into_iter().map(|ty| self.replaced(ty, &changed)).collect()
    }

    /// The type of `expr`, whose parts are read at once: the object literals it may give have the properties of the
    /// values beside them as missing ones. A literal that is the type of both, having less than the other, stays.
    pub(crate) fn read_literals(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        let expr = crate::flow::unparenthesized(expr);
        let mut found = Vec::new();
        if matches!(expr, Expr::Bin(_) | Expr::Cond(_)) {
            literals(expr, &mut found);
        }
        let mut literals: Vec<Literal<'_>> =
            found.into_iter().filter_map(|literal| self.literal_of_join(literal)).collect();
        literals.retain(|literal| !literal.spreads);
        let others = self.types_beside(&[ty], &literals);
        let mut changed: Vec<(TypeId, TypeId)> = Vec::new();
        for literal in &literals {
            let mut properties = self.types.declared_properties(literal.ty);
            let written = properties.len();
            for other in &others {
                if written == 0 || !self.assignable(*other, literal.ty) {
                    self.add_absent(&mut properties, *other);
                }
            }
            if properties.len() > written {
                let padded = self.types.object(properties, Vec::new());
                changed.push((literal.ty, padded));
            }
        }
        if changed.is_empty() {
            return ty;
        }
        self.retype(expr, &changed);
        self.replaced(ty, &changed)
    }

    /// Adds to `properties` those a read of a value of type `other` finds, as optional ones of type `undefined`.
    pub(crate) fn add_absent(&mut self, properties: &mut Vec<Property>, other: TypeId) {
        let opened = self.types.expand(other);
        for property in self.types.declared_properties(opened) {
            let is_read = property.access == crate::intern::Access::Public
                && property.name != crate::inferred_members::CLASS
                && !crate::intern::is_index_key(&property.name);
            if is_read && properties.iter().all(|own| own.name != property.name) {
                properties.push(Property::absent(property.name));
            }
        }
    }

    fn literal_of_join<'a>(&self, expr: &'a Expr) -> Option<Literal<'a>> {
        let Expr::Object(object) = expr else { return None };
        let ty = self.ir.type_of(self.file, expr)?;
        let spreads = object.props.iter().any(|prop| matches!(prop, PropOrSpread::Spread(_)));
        matches!(self.types.get(ty), Type::Object { .. }).then_some(Literal { expr, ty, spreads })
    }

    /// The object types with members among `types` that no literal gives.
    fn types_beside(&mut self, types: &[TypeId], literals: &[Literal<'_>]) -> Vec<TypeId> {
        let empty = self.empty_object();
        let members: Vec<TypeId> = types.iter().flat_map(|ty| self.types.members(*ty)).collect();
        members
            .into_iter()
            .filter(|ty| *ty != empty && literals.iter().all(|literal| literal.ty != *ty))
            .filter(|ty| matches!(self.types.get(*ty), Type::Object { .. } | Type::Instance { .. }))
            .collect()
    }

    /// The type of `literal` beside the others of `all` and the values of the types `others`.
    fn joined_literal(&mut self, literal: &Literal<'_>, all: &[Literal<'_>], others: &[TypeId]) -> TypeId {
        if let Some(whole) = others.iter().find(|other| self.assignable(literal.ty, **other)) {
            return *whole;
        }
        let mut properties = self.types.declared_properties(literal.ty);
        let written = properties.len();
        for other in all.iter().filter(|other| !other.spreads && !std::ptr::eq(other.expr, literal.expr)) {
            for property in self.types.declared_properties(other.ty) {
                if properties.iter().all(|own| own.name != property.name) {
                    properties.push(Property::absent(property.name));
                }
            }
        }
        if properties.len() == written {
            return literal.ty;
        }
        self.types.object(properties, Vec::new())
    }

    /// `ty` with the members `changed` lists replaced.
    fn replaced(&mut self, ty: TypeId, changed: &[(TypeId, TypeId)]) -> TypeId {
        let after = |member: TypeId| changed.iter().find(|(before, _)| *before == member).map_or(member, |(_, ty)| *ty);
        let members: Vec<TypeId> = self.types.members(ty).into_iter().map(after).collect();
        self.types.union(&members)
    }

    /// Records the types that each `[]` and each object literal inside `literal` have in a value of type `whole`.
    fn retype_parts(&mut self, literal: &Expr, whole: TypeId) {
        let Expr::Object(object) = literal else { return };
        let opened = self.types.expand(whole);
        let properties = self.types.declared_properties(opened);
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Prop::KeyValue(pair) = &**prop else { continue };
            let Some(name) = prop_name(&pair.key) else { continue };
            let Some(property) = properties.iter().find(|property| property.name == name) else { continue };
            let mut parts = Vec::new();
            literals(&pair.value, &mut parts);
            for part in parts {
                self.retype_part(part, property.ty);
            }
        }
    }

    /// Records for `part`, an `[]` or an object literal, the member of `kept` that it is.
    fn retype_part(&mut self, part: &Expr, kept: TypeId) {
        let Some(own) = self.ir.type_of(self.file, part) else { return };
        let is_list = matches!(part, Expr::Array(_));
        let members = self.types.members(kept);
        let member = members.into_iter().find(|member| {
            let opened = self.types.expand(*member);
            let is_kind = match self.types.get(opened) {
                Type::Array { .. } => is_list,
                Type::Object { .. } => !is_list,
                _ => false,
            };
            is_kind && self.assignable(own, *member)
        });
        if let Some(member) = member {
            self.ir.expression(self.file, part, member);
            self.retype_parts(part, member);
        }
    }

    /// Records the types the literals in `expr`, and what holds them, have now.
    fn retype(&mut self, expr: &Expr, changed: &[(TypeId, TypeId)]) {
        match expr {
            Expr::Paren(paren) => self.retype(&paren.expr, changed),
            Expr::TsConstAssertion(assertion) => self.retype(&assertion.expr, changed),
            Expr::Cond(cond) => {
                self.retype(&cond.cons, changed);
                self.retype(&cond.alt, changed);
            }
            Expr::Bin(bin) if matches!(bin.op, BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) => {
                self.retype(&bin.right, changed);
            }
            Expr::Object(_) | Expr::Array(_) => {}
            _ => return,
        }
        if let Some(ty) = self.ir.type_of(self.file, expr) {
            let joined = self.replaced(ty, changed);
            if !(matches!(expr, Expr::Object(_)) && self.lacks_some(joined, ty)) {
                self.ir.expression(self.file, expr, joined);
            }
        }
    }

    /// Whether `joined` has not every property of `own`. A literal whose type is that of a value beside it with less
    /// properties makes an object with all of its own, which `JSON.stringify` writes and `Object.keys` lists.
    fn lacks_some(&mut self, joined: TypeId, own: TypeId) -> bool {
        let opened = self.types.expand(joined);
        let known = self.types.declared_properties(opened);
        self.types.declared_properties(own).iter().any(|property| known.iter().all(|one| one.name != property.name))
    }
}
