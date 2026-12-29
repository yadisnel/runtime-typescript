//! Control-flow narrowing (007 T007, FR-003): a condition narrows the names it tests in the code it guards, as the
//! official compiler narrows them: truthiness, `!`, `&&`, `||`, `typeof x === "…"`, and equality with `undefined`,
//! `null` or a literal. An assignment narrows a name to the type assigned.

use std::collections::HashMap;

use rtc_swc::ast::{
    AssignTargetPat, BinaryOp, Decl, ExportSpecifier, Expr, Lit, ModuleDecl, ModuleExportName, ModuleItem,
    ObjectPatProp, Pat, UnaryOp,
};
use rtc_swc::common::{BytePos, Spanned as _};

use crate::binder::{BodyRuns, Checker, ReturnContext, Symbol, SymbolKind};
use crate::intern::{Type, TypeId, well_known};
use crate::optional_chains::{is_chain, property_read};
use crate::walk::{Visit, walk_stmt};

/// What a condition tells about one name: its symbol and its type where the condition has the value it was asked for.
pub(crate) type Fact = (usize, TypeId);

/// The symbol of a name and the path of the properties read from it, joined by dots.
pub(crate) type Place = (usize, String);

/// The root and the path of `super.name`: a property of `this` that no program can name otherwise.
fn super_path(read: &rtc_swc::ast::SuperPropExpr) -> Option<(String, String)> {
    let rtc_swc::ast::SuperProp::Ident(name) = &read.prop else { return None };
    Some((THIS.to_owned(), format!("super.{}", name.sym)))
}

impl Checker {
    /// Opens a frame of narrowed types holding `facts`.
    pub fn push_facts(&mut self, facts: Vec<Fact>) {
        let facts = self.with_destructured(facts);
        self.narrowing.push(facts.into_iter().collect());
    }

    /// Closes the innermost frame of narrowed types.
    pub fn pop_facts(&mut self) {
        self.narrowing.pop();
    }

    /// Narrows `symbol` to `ty` in the innermost frame.
    pub fn narrow_to(&mut self, symbol: usize, ty: TypeId) {
        // The checker opens with a frame that is never closed, so there is always one.
        let innermost = self.narrowing.len() - 1;
        self.narrowing[innermost].insert(symbol, ty);
    }

    /// The type `symbol` is narrowed to at this point, innermost frame first.
    pub fn narrowed(&self, symbol: usize) -> Option<TypeId> {
        // What a function reads through a property may have changed since the code around it told something of it.
        let is_path = self.symbols[symbol].name.contains('.');
        let start = if is_path {
            self.returns.last().map_or(0, |function| function.frames)
        } else {
            self.frames_that_reach(symbol)
        };
        self.narrowing.iter().skip(start).rev().find_map(|frame: &HashMap<usize, TypeId>| frame.get(&symbol).copied())
    }

    /// The first frame that tells something of `symbol` here. A function inside the one that declares it runs when it is
    /// called: what the code around tells holds in it only when the function is a value, and the name is a constant or
    /// nothing assigns it after the function is made. What is told around a field does not hold in its value.
    fn frames_that_reach(&self, symbol: usize) -> usize {
        let Symbol { kind, depth, decl, file, .. } = &self.symbols[symbol];
        let is_exported = *kind == SymbolKind::Let && self.declared.exported_names.contains(&(*file, decl.lo));
        let stops = |function: &&ReturnContext| {
            let assigned = self.declared.last_assigned.get(&symbol).is_some_and(|last| *last > function.start);
            let is_told = match function.runs {
                BodyRuns::Here => true,
                BodyRuns::AsValue => !is_exported && !assigned,
                BodyRuns::Later => false,
            };
            function.scope > *depth && !is_told
        };
        let function = self.returns.iter().rev().find(stops).map_or(0, |function| function.frames);
        let field = self.declared.members.field_frames.iter().rev().find(|(scope, _)| scope >= depth);
        function.max(field.map_or(0, |(_, frames)| *frames))
    }

    /// What `test` tells when it is `truthy` (or falsy).
    pub fn facts(&mut self, test: &Expr, truthy: bool) -> Vec<Fact> {
        match test {
            Expr::Paren(paren) => self.facts(&paren.expr, truthy),
            Expr::TsNonNull(asserted) => self.facts(&asserted.expr, truthy),
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => self.facts(&unary.arg, !truthy),
            Expr::Bin(binary) => match binary.op {
                BinaryOp::LogicalAnd if truthy => self.both(&binary.left, &binary.right, true),
                BinaryOp::LogicalOr if !truthy => self.both(&binary.left, &binary.right, false),
                BinaryOp::LogicalOr => self.either(&binary.left, &binary.right, true),
                BinaryOp::LogicalAnd => self.either(&binary.left, &binary.right, false),
                BinaryOp::EqEqEq | BinaryOp::EqEq => self.equality(&binary.left, &binary.right, truthy, binary.op),
                BinaryOp::NotEqEq | BinaryOp::NotEq => self.equality(&binary.left, &binary.right, !truthy, binary.op),
                BinaryOp::InstanceOf => {
                    let mut facts = if truthy { self.chain_facts(&binary.left) } else { Vec::new() };
                    match self.instance_facts(&binary.left, &binary.right, truthy) {
                        Some(told) => facts.extend(told),
                        None => facts.extend(self.instance_test(&binary.left, &binary.right, truthy)),
                    }
                    facts
                }
                BinaryOp::In => self.in_test(&binary.left, &binary.right, truthy).into_iter().collect(),
                _ => Vec::new(),
            },
            Expr::Call(call) => {
                // What the predicate of `isArray` says of any value is less than what the arrays of a union say.
                let array = if truthy { self.is_array_test(call) } else { None };
                array.map_or_else(|| self.predicate_facts(call, truthy), |fact| vec![fact])
            }
            Expr::Ident(_) | Expr::Member(_) | Expr::OptChain(_) | Expr::SuperProp(_) => {
                // A `const` that holds a condition tells what the condition tells, and its own truthiness.
                let mut facts = self.condition_facts(test, truthy);
                if truthy {
                    facts.extend(self.chain_facts(test));
                }
                facts.extend(self.truth_of_property(test, truthy));
                facts.extend(self.truth_of_reference(test, truthy));
                facts
            }
            // `k = test` tells what `test` tells, and what `k` holds.
            Expr::Assign(assign) => {
                let is_plain = assign.op == rtc_swc::ast::AssignOp::Assign;
                let mut facts = if is_plain { self.facts(&assign.right, truthy) } else { Vec::new() };
                facts.extend(self.truth_of_reference(test, truthy));
                facts
            }
            Expr::Seq(seq) => seq.exprs.last().map(|last| self.facts(last, truthy)).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// What the truth of `test` leaves of the variable or the property it reads or assigns.
    fn truth_of_reference(&mut self, test: &Expr, truthy: bool) -> Option<Fact> {
        let (symbol, ty) = self.reference(test)?;
        let ty = if truthy { self.spelled_out(ty) } else { ty };
        let kept = self.filter(ty, |types, member| truthiness(types, member) != Some(!truthy));
        Some((symbol, if truthy { self.present(kept) } else { kept }))
    }

    fn both(&mut self, left: &Expr, right: &Expr, truthy: bool) -> Vec<Fact> {
        let mut facts = self.facts(left, truthy);
        self.push_facts(facts.clone());
        facts.extend(self.facts(right, truthy));
        self.pop_facts();
        facts
    }

    /// `left || right` when `truthy` is true, `left && right` falsy otherwise: one side has that value, or the left
    /// one the other value and the right one this value. A name either side narrows holds the union of the two.
    fn either(&mut self, left: &Expr, right: &Expr, truthy: bool) -> Vec<Fact> {
        let mut first = self.facts(left, truthy);
        // The right side was checked, and what it assigned is in force: where it does not run, the variable has another
        // type.
        let skipped = self.declared.skipped_operands.get(&self.operand_place(right));
        first.extend(skipped.into_iter().flatten().copied());
        let otherwise = self.facts(left, !truthy);
        self.push_facts(otherwise);
        let second = self.facts(right, truthy);
        self.pop_facts();
        let mut joined: Vec<Fact> = Vec::new();
        // A later fact about a name holds over an earlier one, as in a frame.
        for (symbol, ty) in first.into_iter().rev() {
            if joined.iter().any(|(s, _)| *s == symbol) {
                continue;
            }
            if let Some((_, other)) = second.iter().rev().find(|(s, _)| *s == symbol) {
                joined.push((symbol, self.types.union(&[ty, *other])));
            }
        }
        joined
    }

    /// `left == right` when `equal`, `left != right` otherwise, `loose` for `==` and `!=`.
    fn equality(&mut self, left: &Expr, right: &Expr, equal: bool, op: BinaryOp) -> Vec<Fact> {
        let loose = matches!(op, BinaryOp::EqEq | BinaryOp::NotEq);
        let mut facts = self.compared_chains(left, right, equal, loose);
        self.push_facts(facts.clone());
        facts.extend(self.compared(left, right, equal, loose));
        self.pop_facts();
        facts
    }

    /// What a comparison tells of the values compared, once its chains did not stop.
    pub(crate) fn compared(&mut self, left: &Expr, right: &Expr, equal: bool, loose: bool) -> Vec<Fact> {
        if let Some(fact) = self.typeof_test(left, right, equal).or_else(|| self.typeof_test(right, left, equal)) {
            let mut facts = self.typed_chains(left, right, equal);
            facts.push(fact);
            return facts;
        }
        // `name.key === literal`: a discriminant of the name's union, read directly or through a `const`, which
        // narrows as well.
        let mut facts = Vec::new();
        for (member, other) in [(left, right), (right, left)] {
            facts.extend(if equal { self.constructor_test(member, other) } else { None });
            let aliased = self.alias_of(member).filter(|init| property_read(init).is_some());
            let read = aliased.as_ref().unwrap_or(member);
            if property_read(read).is_some()
                && let Some(value) = self.unit_value(other)
            {
                let nullish = [well_known::NULL, well_known::UNDEFINED];
                let values = if loose && nullish.contains(&value) { &nullish[..] } else { &[value][..] };
                facts.extend(self.discriminant_fact(read, values, equal));
            }
        }
        facts.extend(self.value_equality(left, right, equal, loose));
        for (test, other) in [(left, right), (right, left)] {
            if let Expr::Lit(Lit::Bool(literal)) = unparenthesized(other) {
                facts.extend(self.tested_against(test, equal == literal.value));
            }
        }
        facts
    }

    /// What a condition compared with `true` or `false` (`isText(v) === true`) tells when it is `truthy`; a property read
    /// tells nothing but its own value.
    fn tested_against(&mut self, test: &Expr, truthy: bool) -> Vec<Fact> {
        match unparenthesized(test) {
            Expr::Member(_) | Expr::OptChain(_) => Vec::new(),
            name @ Expr::Ident(_) => self.condition_facts(name, truthy),
            condition => self.facts(condition, truthy),
        }
    }

    /// `name === value` for a literal, `null` or `undefined`: what `name` may hold.
    fn value_equality(&mut self, left: &Expr, right: &Expr, equal: bool, loose: bool) -> Option<Fact> {
        let (name, other) = match (self.reference(left), self.reference(right)) {
            (Some(name), _) => (name, right),
            (_, Some(name)) => (name, left),
            _ => return None,
        };
        let (symbol, ty) = name;
        let matched: Option<TypeId> = if is_undefined(other) {
            Some(well_known::UNDEFINED)
        } else if let Expr::Lit(Lit::Null(_)) = other {
            Some(well_known::NULL)
        } else {
            self.unit_value(other)
        };
        let value = matched?;
        // The chain may be what stopped: nothing is known of the property.
        let read = if self.reference(left).is_some() { left } else { right };
        if equal && value == well_known::UNDEFINED && is_chain(read) && !self.types.members(ty).contains(&value) {
            return None;
        }
        let nullish = value == well_known::NULL || value == well_known::UNDEFINED;
        let kept = if equal {
            if loose && nullish {
                self.filter(ty, |types, m| {
                    types
                        .conjuncts(m)
                        .iter()
                        .any(|part| matches!(types.get(*part), Type::Null | Type::Undefined | Type::Param(_)))
                })
            } else if let Some(open) = self.open_equal_to(ty, value) {
                open
            } else if self.types.members(ty).contains(&value) || self.assignable(value, ty) {
                value
            } else if nullish {
                // A value of a type without it is never equal to it; what the type is may not be known yet.
                let open = |t: &Type| {
                    matches!(t, Type::Unknown | Type::Error | Type::Void | Type::Param(_) | Type::Utility { .. })
                };
                let members = self.types.members(ty);
                if members.iter().any(|m| open(self.types.get(*m))) { value } else { well_known::NEVER }
            } else {
                ty
            }
        } else {
            self.other_than(ty, value, loose)
        };
        Some((symbol, kept))
    }

    /// What is left of `ty` when it does not equal `value`.
    fn other_than(&mut self, ty: TypeId, value: TypeId, loose: bool) -> TypeId {
        if value != well_known::NULL && value != well_known::UNDEFINED {
            // A regular expression has the type of every other one: what differs from it may still be one.
            return if self.is_unit(value) { self.filter(ty, |_, m| m != value) } else { ty };
        }
        let ty = self.spelled_out(ty);
        let other = |m| loose && (m == well_known::NULL || m == well_known::UNDEFINED);
        let kept = self.filter(ty, |types, m| !types.conjuncts(m).iter().any(|part| *part == value || other(*part)));
        if loose { self.present(kept) } else { self.without_one(ty, kept, value) }
    }

    /// What is left of `ty` when it equals `value`, where a type parameter in it may: the parameter and the value
    /// at once when its constraint is a union, which the value chooses from, and the parameter alone otherwise.
    fn open_equal_to(&mut self, ty: TypeId, value: TypeId) -> Option<TypeId> {
        let members = self.types.members(ty);
        let is_open =
            |m: &TypeId| self.types.conjuncts(*m).iter().any(|p| matches!(self.types.get(*p), Type::Param(_)));
        if !members.iter().any(is_open) {
            return None;
        }
        let chooses = |types: &crate::intern::Interner, m: TypeId| match types.get(m) {
            Type::Param(param) => types.constraint(*param).is_some_and(|c| types.members(c).len() > 1),
            _ => true,
        };
        let met = |m| if chooses(&self.types, m) { self.types.intersect(&[m, value]) } else { m };
        let kept: Vec<TypeId> = members.into_iter().map(met).collect();
        let kept = self.types.union(&kept);
        (kept != well_known::NEVER).then_some(kept)
    }

    /// `unknown` as the union a test for `null` or `undefined` narrows: `{} | null | undefined`.
    fn spelled_out(&mut self, ty: TypeId) -> TypeId {
        if ty != well_known::UNKNOWN {
            return ty;
        }
        let object = self.empty_object();
        self.types.union(&[object, well_known::NULL, well_known::UNDEFINED])
    }

    /// The type of an operand with a single value: a literal, or anything whose type is one (`Mode.On`, a `const`
    /// that holds a literal), which narrows as the literal does.
    fn unit_value(&mut self, operand: &Expr) -> Option<TypeId> {
        match operand {
            Expr::Lit(lit) => Some(self.literal_type(lit)),
            _ => self.ir.type_of(self.file, operand).filter(|ty| self.is_unit(*ty)),
        }
    }

    /// Whether a type has one value: a literal or a member of an enum.
    pub(crate) fn is_unit(&self, ty: TypeId) -> bool {
        matches!(
            self.types.get(ty),
            Type::StringLiteral(_)
                | Type::NumberLiteral(_)
                | Type::BigIntLiteral(_)
                | Type::BooleanLiteral(_)
                | Type::EnumMember { .. }
                | Type::Null
                | Type::Undefined
        )
    }

    /// `typeof name === "tag"`.
    fn typeof_test(&mut self, operand: &Expr, tag: &Expr, equal: bool) -> Option<Fact> {
        let Expr::Unary(unary) = operand else { return None };
        if unary.op != UnaryOp::TypeOf {
            return None;
        }
        let Expr::Lit(Lit::Str(tag)) = tag else { return None };
        let tag = tag.value.to_string_lossy().into_owned();
        let (symbol, ty) = self.reference(&unary.arg)?;
        if ty == well_known::UNKNOWN {
            return equal.then(|| (symbol, self.typeof_type(&tag)));
        }
        // A type parameter may hold any member of its constraint, and anything without one: it stays where some
        // of those may have the tag, and where some may not.
        let is_function = |types: &crate::intern::Interner, m: TypeId| {
            m != well_known::NON_PRIMITIVE && possible_tags(types, m).contains(&"function")
        };
        let functions = tag == "function" && self.types.members(ty).into_iter().any(|m| is_function(&self.types, m));
        // The function an `object` may be is one of those the type names, if it names any.
        let ty = if functions && equal { self.filter(ty, |_, m| m != well_known::NON_PRIMITIVE) } else { ty };
        let kept = self.filter(ty, |types, member| {
            let tags = possible_tags(types, member);
            if equal { tags.iter().any(|t| *t == tag) } else { tags.iter().any(|t| *t != tag) }
        });
        let kept = if equal { self.tagged(kept, &tag) } else { kept };
        Some((symbol, if equal { self.with_boxed(kept, ty, &tag) } else { kept }))
    }

    /// `kept`, what a value of type `ty` whose `typeof` is `tag` may be, with the primitive the tag says where a member
    /// of `ty` takes it: `{ length: number }` takes a `string`, and `{}` any value.
    fn with_boxed(&mut self, kept: TypeId, ty: TypeId, tag: &str) -> TypeId {
        let named = self.typeof_type(tag);
        let empty = self.empty_object();
        if named == well_known::ERROR || named == well_known::UNDEFINED {
            return kept;
        }
        let named = self.without(named, &[well_known::NULL]);
        let mut found = self.types.members(kept);
        for member in self.types.members(ty) {
            let is_object = matches!(self.types.get(member), Type::Object { .. } | Type::Instance { .. });
            let is_boxed = named != well_known::NON_PRIMITIVE
                && is_object
                && !found.contains(&member)
                && self.assignable(named, member);
            // An `object` may be a function.
            let is_function = tag == "function" && found.contains(&well_known::NON_PRIMITIVE);
            if member == empty || is_boxed || is_function && member == well_known::NON_PRIMITIVE {
                found.retain(|kept| *kept != member);
                found.push(named);
            }
        }
        self.types.union(&found)
    }

    /// `ty` without `null` and `undefined`, also those a type parameter in it may be by its constraint.
    pub(crate) fn defined_part(&mut self, ty: TypeId) -> TypeId {
        let defined = self.non_null(ty);
        self.filter(defined, |_, member| member != well_known::NULL && member != well_known::UNDEFINED)
    }

    /// `ty` with each type parameter in it known not to be `null` or `undefined`: `T & {}` where it might be.
    pub(crate) fn present(&mut self, ty: TypeId) -> TypeId {
        let object = self.empty_object();
        self.meet_params(ty, object)
    }

    /// `kept`, what `ty` leaves without `value`, `null` or `undefined`, with each type parameter in it known not to be
    /// `value`: `T & ({} | null)` where it might also be the other one, which `ty` does not say.
    fn without_one(&mut self, ty: TypeId, kept: TypeId, value: TypeId) -> TypeId {
        let other = if value == well_known::NULL { well_known::UNDEFINED } else { well_known::NULL };
        let may_be_other = self.types.members(kept).into_iter().any(|member| {
            let bounds = self.types.conjuncts(member).into_iter().map(|part| match self.types.get(part) {
                Type::Param(param) => self.types.constraint(*param).unwrap_or(well_known::UNKNOWN),
                _ => self.read_as(part),
            });
            let bounds: Vec<TypeId> = bounds.collect();
            bounds.into_iter().all(|bound| self.assignable(other, bound))
        });
        let mut implied = self.empty_object();
        if may_be_other && !self.types.members(ty).contains(&other) {
            implied = self.types.union(&[implied, other]);
        }
        self.meet_params(kept, implied)
    }

    /// `ty` with each type parameter in it known to be a value whose `typeof` is `tag`.
    fn tagged(&mut self, ty: TypeId, tag: &str) -> TypeId {
        let implied = self.typeof_type(tag);
        if implied == well_known::ERROR { ty } else { self.meet_params(ty, implied) }
    }

    /// `ty` with each type parameter in it that may be something else than an `implied` one, together with it.
    fn meet_params(&mut self, ty: TypeId, implied: TypeId) -> TypeId {
        let members: Vec<TypeId> = self
            .types
            .members(ty)
            .into_iter()
            .map(|member| {
                let is_open = |m: &TypeId| matches!(self.types.get(*m), Type::Param(_) | Type::Utility { .. });
                let open = self.types.conjuncts(member).iter().any(is_open);
                if open && !self.assignable(member, implied) {
                    self.types.intersect(&[member, implied])
                } else {
                    member
                }
            })
            .collect();
        self.types.union(&members)
    }

    /// A function of which nothing else is known: it takes any arguments and gives a value that is not checked.
    fn any_function(&mut self) -> TypeId {
        let element = well_known::ERROR;
        let rest = self.types.intern(Type::Array { element, readonly: false });
        crate::builtins::function(&mut self.types, &[("args", rest, false, true)], well_known::ERROR)
    }

    /// The type of an `unknown` value whose `typeof` is `tag`: `object` reads as an object of no known field, or
    /// `null`.
    fn typeof_type(&mut self, tag: &str) -> TypeId {
        match tag {
            "string" => well_known::STRING,
            "number" => well_known::NUMBER,
            "boolean" => well_known::BOOLEAN,
            "bigint" => well_known::BIGINT,
            "symbol" => well_known::SYMBOL,
            "undefined" => well_known::UNDEFINED,
            "object" => self.types.union(&[well_known::NON_PRIMITIVE, well_known::NULL]),
            "function" => self.any_function(),
            // The comparison with another text is reported.
            _ => well_known::ERROR,
        }
    }

    /// `name instanceof C`: where it holds, the members that are instances of `C`, or `C` itself for a member it is a
    /// kind of; the other members where it does not.
    fn instance_test(&mut self, operand: &Expr, class: &Expr, truthy: bool) -> Option<Fact> {
        let (symbol, ty) = self.reference(operand)?;
        if ty == well_known::ERROR {
            return truthy.then(|| (symbol, self.tested_instance(class).unwrap_or(ty)));
        }
        if let Some(kind) = self.library_kind(class) {
            let kept = self.filter(ty, |types, member| kind.holds(types.get(member)) == truthy);
            // A type parameter that may be anything, or a value only known to be there, is some object there.
            let empty = self.empty_object();
            let kept = match self.types.get(kept) {
                Type::Param(param) if truthy && self.types.constraint(*param).is_none() => well_known::NON_PRIMITIVE,
                _ if truthy && kept == empty => well_known::NON_PRIMITIVE,
                _ => kept,
            };
            // A primitive keeps its type, and nothing is known of another value that was of none of those kinds.
            if truthy && kept == well_known::NEVER && self.types.members(ty).iter().all(|m| self.is_primitive(*m)) {
                return None;
            }
            let kept = match kind {
                _ if !truthy || kept != well_known::NEVER => kept,
                // What `Array.isArray` leaves of a value that may be an array of anything.
                LibraryKind::Array => {
                    let any_array = self.types.intern(Type::Array { element: well_known::ERROR, readonly: false });
                    self.narrowed_to(ty, any_array, false)
                }
                _ => well_known::ERROR,
            };
            return Some((symbol, kept));
        }
        let Some(instance) = self.tested_instance(class) else {
            return truthy.then_some((symbol, well_known::ERROR));
        };
        let kept = if truthy { self.narrowed_to(ty, instance, true) } else { self.narrowed_from(ty, instance, true) };
        Some((symbol, kept))
    }

    /// The kind of value one of the library's constructors `Object`, `Function` and `Array` makes, when `class` names
    /// it.
    fn library_kind(&self, class: &Expr) -> Option<LibraryKind> {
        let Expr::Ident(name) = class else { return None };
        let kind = match &*name.sym {
            "Object" => LibraryKind::Object,
            "Function" => LibraryKind::Function,
            "Array" => LibraryKind::Array,
            _ => return None,
        };
        self.lookup(&name.sym).is_none().then_some(kind)
    }

    /// `"key" in name`, as the official compiler narrows it: the members of a union that have the key (or that do
    /// not, where it does not hold); an object without the key, or `unknown`, gains it with the type `unknown`.
    fn in_test(&mut self, key: &Expr, operand: &Expr, truthy: bool) -> Option<Fact> {
        let key = self.member_key_name(key, true)?;
        let (symbol, ty) = self.reference(operand)?;
        if ty == well_known::ERROR {
            return None;
        }
        let has = |types: &crate::intern::Interner, member: TypeId| matches!(types.get(member), Type::Object { properties, .. } if properties.iter().any(|p| p.name == key));
        let is_union = matches!(self.types.get(ty), Type::Union(_));
        let known = if is_union { self.members_with(ty, &key, true) } else { Vec::new() };
        if !known.is_empty() {
            let kept = if truthy { known } else { self.members_with(ty, &key, false) };
            return Some((symbol, self.types.union(&kept)));
        }
        if !truthy || has(&self.types, ty) {
            return None;
        }
        if matches!(self.types.get(ty), Type::Union(_) | Type::Param(_) | Type::Intersection(_)) {
            if self.property(ty, &key).is_some() {
                return None;
            }
            let properties = vec![crate::intern::Property::new(&key, well_known::UNKNOWN)];
            let holder = self.types.intern(Type::Object { properties, calls: Vec::new() });
            return Some((symbol, self.types.intersect(&[ty, holder])));
        }
        let (mut properties, calls) = match self.types.get(ty).clone() {
            Type::Object { properties, calls } => (properties, calls),
            Type::Unknown | Type::NonPrimitive => (Vec::new(), Vec::new()),
            _ => return None,
        };
        properties.push(crate::intern::Property {
            name: key,
            ty: well_known::UNKNOWN,
            optional: false,
            readonly: false,
            access: crate::intern::Access::Public,
            place: crate::intern::Place::Own,
            setter: None,
        });
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        Some((symbol, self.types.intern(Type::Object { properties, calls })))
    }

    /// The members of the union `ty` that may have the property `key`, or that may lack it: an optional one may be there
    /// or not, unless it only says what the literals beside this one have.
    fn members_with(&mut self, ty: TypeId, key: &str, present: bool) -> Vec<TypeId> {
        let members = self.types.members(ty).into_iter();
        members.filter(|member| self.may_have(*member, key, present)).collect()
    }

    fn may_have(&mut self, member: TypeId, key: &str, present: bool) -> bool {
        let opened = self.types.expand(member);
        let Type::Object { properties, .. } = self.types.get(opened).clone() else {
            return self.property(opened, key).is_some() == present;
        };
        match properties.iter().find(|p| p.name == key) {
            Some(own) if present => own.place != crate::intern::Place::Absent,
            Some(own) => own.optional,
            // An index signature says that the property may be there, and it may be missing.
            None => !present || self.types.index_for(&properties, key).is_some(),
        }
    }

    /// `Array.isArray(name)` when it is true: the array members of a union, the readonly ones included. `None` for a type
    /// without them, or with another member that takes any array, as `object`: the predicate of the library tells it.
    fn is_array_test(&mut self, call: &rtc_swc::ast::CallExpr) -> Option<Fact> {
        let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Member(member) = callee.as_ref() else { return None };
        let is_array = matches!(member.obj.as_ref(), Expr::Ident(o) if &*o.sym == "Array" && self.lookup("Array").is_none())
            && matches!(&member.prop, rtc_swc::ast::MemberProp::Ident(p) if &*p.sym == "isArray");
        let [argument] = call.args.as_slice() else { return None };
        if !is_array {
            return None;
        }
        let (symbol, ty) = self.reference(&argument.expr)?;
        let array = |types: &crate::intern::Interner, m: TypeId| {
            matches!(types.get(m), Type::Array { .. } | Type::Tuple { .. })
        };
        let opened = self.opened_arrays(ty);
        let any_array = self.types.intern(Type::Array { element: well_known::ERROR, readonly: false });
        let others = self.filter(opened, |types, member| !array(types, member));
        if self.types.members(others).into_iter().any(|member| self.is_wider(member, any_array)) {
            return None;
        }
        let kept = self.filter(opened, array);
        (kept != well_known::NEVER).then_some((symbol, kept))
    }

    /// `ty` with the aliases among its members that name an array, a tuple or a union put in place: an alias that
    /// names itself stays a reference.
    fn opened_arrays(&mut self, ty: TypeId) -> TypeId {
        let mut members = Vec::new();
        for member in self.types.members(ty) {
            let opened = self.types.expand(member);
            match self.types.get(opened) {
                Type::Union(_) => members.extend(self.types.members(opened)),
                Type::Array { .. } | Type::Tuple { .. } => members.push(opened),
                _ => members.push(member),
            }
        }
        self.types.union(&members)
    }

    /// The symbol a name refers to and its type at this point.
    pub(crate) fn reference(&mut self, expr: &Expr) -> Option<(usize, TypeId)> {
        let expr = without_assertions(expr);
        let symbol = match expr {
            Expr::Ident(ident) => self.lookup(&ident.sym)?,
            Expr::Member(_) | Expr::OptChain(_) | Expr::SuperProp(_) => self.path_symbol(expr)?,
            Expr::This(_) => self.this_symbol()?,
            // An assignment gives what its target holds after it, and a comma what its last operand gives.
            Expr::Assign(assign) if is_plain_or_logical(assign.op) => self.target_symbol(&assign.left)?,
            Expr::Seq(seq) => return self.reference(seq.exprs.last()?),
            _ => return None,
        };
        // An alias that names itself stands for what it is, and so do the members that are one.
        let ty = self.type_here(symbol);
        let ty = self.opened(ty);
        Some((symbol, self.opened(ty)))
    }

    /// The root name and the path of a chain of property reads, `a.b.c` as `("a", "b.c")`.
    fn property_path(&self, expr: &Expr) -> Option<(String, String)> {
        if let Expr::SuperProp(read) = without_assertions(expr) {
            return super_path(read);
        }
        self.member_path(property_read(expr)?)
    }

    /// [`Self::property_path`] of a property read.
    pub(crate) fn member_path(&self, member: &rtc_swc::ast::MemberExpr) -> Option<(String, String)> {
        let name = match &member.prop {
            rtc_swc::ast::MemberProp::Ident(name) => name.sym.to_string(),
            rtc_swc::ast::MemberProp::Computed(computed) => self.steady_key(&computed.expr)?,
            rtc_swc::ast::MemberProp::PrivateName(name) => format!("#{}", name.name),
        };
        let root = match without_assertions(&member.obj) {
            Expr::Ident(root) => root.sym.to_string(),
            Expr::This(_) => THIS.to_owned(),
            inner => {
                let (root, path) = self.property_path(inner)?;
                return Some((root, format!("{path}.{name}")));
            }
        };
        Some((root, name))
    }

    /// A computed key that names the same property at each read: a literal (`a["x"]` reads what `a.x` reads, `a[0]` an
    /// element, written `[0]`), a `const` that holds one, or a name that is never assigned again.
    pub(crate) fn steady_key(&self, key: &Expr) -> Option<String> {
        match key {
            Expr::Lit(Lit::Str(key)) => Some(key.value.to_string_lossy().into_owned()),
            Expr::Tpl(text) if text.exprs.is_empty() => {
                text.quasis.first()?.cooked.as_ref().map(|text| text.to_string_lossy().into_owned())
            }
            Expr::Lit(Lit::Num(index)) => Some(format!("[{}]", index.value)),
            Expr::Ident(name) => self.steady_name(&name.sym),
            _ => None,
        }
    }

    /// [`Self::steady_key`] of the name `name`.
    fn steady_name(&self, name: &str) -> Option<String> {
        let symbol = self.lookup(name)?;
        if let Some(value @ Expr::Lit(_)) = self.declared.const_values.get(&symbol) {
            return self.steady_key(value);
        }
        let steady = match self.symbols[symbol].kind {
            SymbolKind::Const => true,
            SymbolKind::Parameter | SymbolKind::Let => !self.declared.reassigned.contains(&symbol),
            _ => false,
        };
        steady.then(|| format!("[{symbol}: {name}]"))
    }

    /// The symbol a condition gave the property read `root.a.b`, if any.
    pub(crate) fn narrowed_path(&self, member: &rtc_swc::ast::MemberExpr) -> Option<usize> {
        let (root, path) = self.member_path(member)?;
        let root =
            if root == THIS { self.declared.this_symbols.last().copied().flatten()? } else { self.lookup(&root)? };
        self.path_symbols.get(&(root, path)).copied()
    }

    /// The symbols of what `names`, given by [`assigned_in`], name here: names, with the properties read through them,
    /// and properties.
    pub(crate) fn assigned_symbols(&self, names: &[String]) -> Vec<usize> {
        let mut out = Vec::new();
        for name in names {
            let Some((root, path)) = name.split_once(PATH) else {
                let Some(symbol) = self.lookup(name) else { continue };
                out.push(symbol);
                out.extend(self.path_symbols.iter().filter(|((root, _), _)| *root == symbol).map(|(_, path)| *path));
                continue;
            };
            let root =
                if root == THIS { self.declared.this_symbols.last().copied().flatten() } else { self.lookup(root) };
            let path: Vec<String> = path.split('.').filter_map(|part| self.steady_part(part)).collect();
            out.extend(root.and_then(|root| self.path_symbols.get(&(root, path.join(".")))));
        }
        out
    }

    /// A part of the path [`written_path`] gives, with the name that is its key as [`Self::steady_name`] gives it.
    fn steady_part(&self, part: &str) -> Option<String> {
        match part.strip_prefix('[').and_then(|part| part.strip_suffix(']')) {
            Some(key) if !key.starts_with(|c: char| c.is_ascii_digit() || c == '-') => self.steady_name(key),
            _ => Some(part.to_owned()),
        }
    }

    /// The symbol of the property `member` once it is assigned: the one a condition gave it, or one of its own when
    /// its type is a union, the only ones an assignment narrows. An element of a list may be missing until then.
    pub(crate) fn assigned_path(&mut self, member: &rtc_swc::ast::MemberExpr) -> Option<usize> {
        if let Some(symbol) = self.narrowed_path(member) {
            return Some(symbol);
        }
        let (root, path) = self.member_path(member)?;
        let object = self.ir.type_of(self.file, &member.obj)?;
        let ty = match (path.rsplit('.').next()?, &member.prop) {
            (name, rtc_swc::ast::MemberProp::Computed(computed)) if name.starts_with('[') => {
                let index = self.ir.type_of(self.file, &computed.expr)?;
                self.indexed(object, index, member.span)
            }
            (name, _) => self.property(object, name)?,
        };
        if !matches!(self.types.get(ty), Type::Union(_) | Type::Boolean) {
            return None;
        }
        self.symbol_at(&root, path.clone(), ty)
    }

    /// What is known here of the elements of `value`, a name or a chain of reads, by the part of their path: `[0]`.
    pub(crate) fn narrowed_parts(&self, value: &Expr) -> HashMap<String, TypeId> {
        let value = without_assertions(value);
        let (root, prefix) = match (value, self.property_path(value)) {
            (Expr::Ident(name), _) => (name.sym.to_string(), String::new()),
            (_, Some((root, path))) => (root, format!("{path}.")),
            _ => return HashMap::new(),
        };
        let root = if root == THIS { self.declared.this_symbols.last().copied().flatten() } else { self.lookup(&root) };
        let of_value = self.path_symbols.iter().filter(|((of, _), _)| Some(*of) == root);
        let parts = of_value.filter_map(|((_, path), symbol)| Some((path.strip_prefix(&prefix)?, *symbol)));
        let parts = parts.filter(|(part, _)| part.starts_with('[') && !part.contains('.'));
        parts.filter_map(|(part, symbol)| Some((part.to_owned(), self.narrowed(symbol)?))).collect()
    }

    /// The type the conditions around `super.name` leave it, if any does.
    pub(crate) fn narrowed_super(&self, read: &rtc_swc::ast::SuperPropExpr) -> Option<TypeId> {
        let this = self.declared.this_symbols.last().copied().flatten()?;
        let symbol = self.path_symbols.get(&(this, super_path(read)?.1))?;
        self.narrowed(*symbol)
    }

    /// The symbol of a property read `root.a.b` whose root is a name: found, or made with the read's type as its
    /// declared type.
    fn path_symbol(&mut self, expr: &Expr) -> Option<usize> {
        let (root, path) = self.property_path(expr)?;
        let ty = self.property_read_type(expr);
        self.symbol_at(&root, path, ty?)
    }

    /// The symbol of the property at `path` from the name `root`: the one it has, or a new one of type `ty`.
    pub(crate) fn symbol_at(&mut self, root: &str, path: String, ty: TypeId) -> Option<usize> {
        let root = if root == THIS { self.this_symbol()? } else { self.lookup(root)? };
        if let Some(symbol) = self.path_symbols.get(&(root, path.clone())) {
            return Some(*symbol);
        }
        let index = self.symbols.len();
        let mut symbol = self.symbols[root].clone();
        symbol.ty = ty;
        symbol.name = format!("{}.{path}", symbol.name);
        symbol.alias = None;
        symbol.assigned = true;
        self.symbols.push(symbol);
        self.path_symbols.insert((root, path), index);
        Some(index)
    }

    /// The place `expr` is, the symbol of a name and the path of the properties read from it; none for any other
    /// expression.
    pub(crate) fn place_of(&mut self, expr: &Expr) -> Option<Place> {
        match unparenthesized(expr) {
            Expr::Ident(name) => Some((self.lookup(&name.sym)?, String::new())),
            Expr::This(_) => Some((self.this_symbol()?, String::new())),
            read @ (Expr::Member(_) | Expr::OptChain(_)) => {
                let (root, path) = self.property_path(read)?;
                let root = if root == THIS { self.this_symbol()? } else { self.lookup(&root)? };
                Some((root, path))
            }
            _ => None,
        }
    }

    /// The place of the property `name` of what is at `place`, and the type a condition or an assignment left it with.
    pub(crate) fn property_at(&self, (root, path): &Place, name: &str) -> (Place, Option<TypeId>) {
        let path = if path.is_empty() { name.to_owned() } else { format!("{path}.{name}") };
        let place = (*root, path);
        let narrowed = self.path_symbols.get(&place).and_then(|symbol| self.narrowed(*symbol));
        (place, narrowed)
    }

    /// The symbol `this` stands for in the function being checked, made the first time a path needs it; none where
    /// `this` has no type.
    fn this_symbol(&mut self) -> Option<usize> {
        let Some(crate::binder::ThisContext::Typed(ty)) = self.this_types.last().copied() else { return None };
        if let Some(Some(symbol)) = self.declared.this_symbols.last() {
            return Some(*symbol);
        }
        let ty = self.own_this(ty);
        let index = self.symbols.len();
        self.symbols.push(Symbol {
            ty,
            kind: SymbolKind::Const,
            decl: rtc_swc::common::DUMMY_SP,
            assigned: true,
            reached: true,
            duplicate_reported: false,
            alias: None,
            name: THIS.to_owned(),
            file: self.file,
            depth: self.scopes.len(),
        });
        if let Some(slot) = self.declared.this_symbols.last_mut() {
            *slot = Some(index);
        }
        Some(index)
    }

    /// Enters a function or member where `this` is `context`.
    pub(crate) fn push_this(&mut self, context: crate::binder::ThisContext) {
        self.this_types.push(context);
        self.declared.this_symbols.push(None);
    }

    /// Leaves the function or member [`Checker::push_this`] entered.
    pub(crate) fn pop_this(&mut self) {
        self.this_types.pop();
        self.declared.this_symbols.pop();
    }

    /// After an assignment to `name`, the property reads rooted at it hold their declared types again.
    pub(crate) fn forget_paths(&mut self, root: usize) {
        let paths: Vec<usize> =
            self.path_symbols.iter().filter(|((r, _), _)| *r == root).map(|(_, symbol)| *symbol).collect();
        for symbol in paths {
            let declared = self.symbols[symbol].ty;
            self.narrow_to(symbol, declared);
        }
    }

    /// The members of `ty` that `keep` keeps, `boolean` split into `true` and `false`.
    fn filter(&mut self, ty: TypeId, keep: impl Fn(&crate::intern::Interner, TypeId) -> bool) -> TypeId {
        if ty == well_known::ERROR {
            return ty;
        }
        let mut members = Vec::new();
        for member in self.types.members(ty) {
            if member == well_known::BOOLEAN {
                members.extend([well_known::TRUE, well_known::FALSE]);
            } else {
                members.push(member);
            }
        }
        let kept: Vec<TypeId> = members.into_iter().filter(|m| keep(&self.types, *m)).collect();
        let kept: Vec<TypeId> = kept.into_iter().map(|m| self.filter_constraint(m, &keep)).collect();
        self.types.union(&kept)
    }

    /// A type parameter that may only be some members of its constraint: the parameter and those members at once.
    fn filter_constraint(
        &mut self,
        member: TypeId,
        keep: &impl Fn(&crate::intern::Interner, TypeId) -> bool,
    ) -> TypeId {
        let Type::Param(param) = self.types.get(member) else { return member };
        let Some(constraint) = self.types.constraint(*param) else { return member };
        let all = self.types.members(constraint);
        let kept: Vec<TypeId> = all.iter().copied().filter(|m| keep(&self.types, *m)).collect();
        if kept.is_empty() || kept.len() == all.len() {
            return member;
        }
        let kept = self.types.union(&kept);
        self.types.intersect(&[member, kept])
    }

    /// The type of a literal.
    pub fn literal_type(&mut self, lit: &Lit) -> TypeId {
        match lit {
            Lit::Num(n) => self.types.intern(Type::NumberLiteral(n.value.to_bits())),
            Lit::Str(s) => self.types.intern(Type::StringLiteral(s.value.to_string_lossy().into_owned())),
            Lit::Bool(b) => self.types.intern(Type::BooleanLiteral(b.value)),
            Lit::Null(_) => well_known::NULL,
            Lit::BigInt(n) => self.types.big_literal(n, false),
            Lit::Regex(_) => self.library_type("RegExp").unwrap_or(well_known::ERROR),
            Lit::JSXText(_) => well_known::ERROR,
        }
    }
}

/// The values the library's own constructors make.
#[derive(Clone, Copy)]
enum LibraryKind {
    /// Any object.
    Object,
    /// Functions and classes.
    Function,
    /// Arrays and tuples, `readonly` ones too.
    Array,
}

impl LibraryKind {
    /// Whether a value of type `ty` is of this kind.
    fn holds(self, ty: &Type) -> bool {
        match (self, ty) {
            (_, Type::Error) | (LibraryKind::Function, Type::Class(_)) => true,
            (LibraryKind::Function, Type::Object { calls, .. }) => !calls.is_empty(),
            (LibraryKind::Array, _) => matches!(ty, Type::Array { .. } | Type::Tuple { .. }),
            (LibraryKind::Object, _) => {
                matches!(
                    ty,
                    Type::Object { .. }
                        | Type::Array { .. }
                        | Type::Tuple { .. }
                        | Type::Class(_)
                        | Type::Instance { .. }
                        | Type::Param(_)
                        | Type::NonPrimitive
                )
            }
            _ => false,
        }
    }
}

pub(crate) fn is_undefined(expr: &Expr) -> bool {
    matches!(expr, Expr::Ident(ident) if &*ident.sym == "undefined")
}

/// Whether every value of `ty` is truthy (`Some(true)`), falsy (`Some(false)`), or either (`None`).
pub(crate) fn truthiness(types: &crate::intern::Interner, id: TypeId) -> Option<bool> {
    match types.get(id) {
        Type::Intersection(members) => members.iter().find_map(|m| truthiness(types, *m)),
        Type::Undefined | Type::Null | Type::Void => Some(false),
        Type::BooleanLiteral(value) => Some(*value),
        Type::NumberLiteral(bits) => Some(f64::from_bits(*bits) != 0.0 && !f64::from_bits(*bits).is_nan()),
        Type::BigIntLiteral(digits) => Some(digits != "0"),
        Type::StringLiteral(text) => Some(!text.is_empty()),
        Type::Object { .. } | Type::NonPrimitive | Type::Array { .. } | Type::Tuple { .. } => Some(true),
        _ => None,
    }
}

/// The tags `typeof` may give a value of type `id`: one for a concrete type, those of the members of what is known of a
/// type parameter or a type that waits for one, and every tag where nothing is.
fn possible_tags(types: &crate::intern::Interner, id: TypeId) -> Vec<&'static str> {
    if id == well_known::NON_PRIMITIVE {
        return vec!["object", "function"];
    }
    // `{}` is any value that is not `null` or `undefined`.
    if matches!(types.get(id), Type::Object { properties, calls } if properties.is_empty() && calls.is_empty()) {
        return ALL_TAGS.into_iter().filter(|tag| *tag != "undefined").collect();
    }
    if let Type::Intersection(members) = types.get(id) {
        let mut tags = ALL_TAGS.to_vec();
        // A marked primitive is the primitive, whatever members its mark has.
        let marked = members.iter().any(|member| types.is_plain(*member));
        for member in members.iter().filter(|member| !marked || types.is_plain(**member)) {
            let own = possible_tags(types, *member);
            tags.retain(|tag| own.contains(tag));
        }
        return tags;
    }
    let known = match types.get(id) {
        Type::Param(param) => types.constraint(*param),
        // A type that waits for a type parameter: what is known of it.
        Type::Utility { .. } => types.bounds(id).map(|bounds| bounds.read),
        Type::Unknown | Type::Error => None,
        ty => return vec![typeof_tag(ty)],
    };
    match known {
        Some(constraint) if constraint != id => {
            types.members(constraint).into_iter().flat_map(|m| possible_tags(types, m)).collect()
        }
        _ => ALL_TAGS.to_vec(),
    }
}

/// Whether a value of type `ty` always has one of the tags `tests` are, the values a `switch` on `typeof` compares.
pub(crate) fn tags_covered<'a>(
    types: &crate::intern::Interner,
    ty: TypeId,
    tests: impl Iterator<Item = &'a Expr>,
) -> bool {
    let covered: Vec<String> = tests
        .filter_map(|test| match test {
            Expr::Lit(Lit::Str(tag)) => Some(tag.value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    let tags: Vec<&str> = if matches!(types.get(ty), Type::Unknown | Type::Error) {
        ALL_TAGS.to_vec()
    } else {
        types.members(ty).into_iter().flat_map(|member| possible_tags(types, member)).collect()
    };
    tags.iter().all(|tag| covered.iter().any(|name| name == tag))
}

/// What `typeof` gives for a value of some type.
const ALL_TAGS: [&str; 8] = ["string", "number", "boolean", "bigint", "symbol", "undefined", "object", "function"];

fn typeof_tag(ty: &Type) -> &'static str {
    match ty {
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => "string",
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => "number",
        Type::Boolean | Type::BooleanLiteral(_) => "boolean",
        Type::BigInt | Type::BigIntLiteral(_) => "bigint",
        Type::Symbol => "symbol",
        Type::Undefined | Type::Void => "undefined",
        Type::Object { calls, .. } if !calls.is_empty() => "function",
        _ => "object",
    }
}

/// What separates the root of a property from its path among the names of [`assigned_in`].
const PATH: char = '\0';

/// The names assigned in `stmt`, outside nested functions, and the properties, as their root, [`PATH`] and their path.
pub(crate) fn assigned_in(stmt: &rtc_swc::ast::Stmt, out: &mut Vec<String>) {
    use rtc_swc::ast::{Decl, Stmt};
    match stmt {
        Stmt::Expr(expr) => assigned_in_expr(&expr.expr, out),
        Stmt::Block(block) => block.stmts.iter().for_each(|s| assigned_in(s, out)),
        Stmt::If(branch) => {
            assigned_in_expr(&branch.test, out);
            assigned_in(&branch.cons, out);
            if let Some(alt) = &branch.alt {
                assigned_in(alt, out);
            }
        }
        Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForOf(_) | Stmt::ForIn(_) => {
            assigned_in_loop(stmt, out);
        }
        Stmt::Labeled(labeled) => assigned_in(&labeled.body, out),
        Stmt::Switch(switch) => switch.cases.iter().flat_map(|c| &c.cons).for_each(|s| assigned_in(s, out)),
        Stmt::Try(attempt) => {
            attempt.block.stmts.iter().for_each(|s| assigned_in(s, out));
            if let Some(handler) = &attempt.handler {
                handler.body.stmts.iter().for_each(|s| assigned_in(s, out));
            }
            if let Some(finalizer) = &attempt.finalizer {
                finalizer.stmts.iter().for_each(|s| assigned_in(s, out));
            }
        }
        Stmt::Return(ret) => ret.arg.iter().for_each(|e| assigned_in_expr(e, out)),
        Stmt::Throw(throw) => assigned_in_expr(&throw.arg, out),
        Stmt::Decl(Decl::Var(var)) => {
            var.decls.iter().filter_map(|d| d.init.as_deref()).for_each(|e| assigned_in_expr(e, out));
        }
        _ => {}
    }
}

/// The names a loop statement assigns.
fn assigned_in_loop(stmt: &rtc_swc::ast::Stmt, out: &mut Vec<String>) {
    use rtc_swc::ast::{ForHead, Stmt, VarDeclOrExpr};
    match stmt {
        Stmt::While(looping) => {
            assigned_in_expr(&looping.test, out);
            assigned_in(&looping.body, out);
        }
        Stmt::DoWhile(looping) => {
            assigned_in(&looping.body, out);
            assigned_in_expr(&looping.test, out);
        }
        Stmt::For(looping) => {
            if let Some(VarDeclOrExpr::Expr(init)) = &looping.init {
                assigned_in_expr(init, out);
            }
            looping.test.iter().chain(&looping.update).for_each(|e| assigned_in_expr(e, out));
            assigned_in(&looping.body, out);
        }
        Stmt::ForOf(looping) => {
            if let ForHead::Pat(pat) = &looping.left {
                assigned_by(pat, out);
            }
            assigned_in(&looping.body, out);
        }
        Stmt::ForIn(looping) => {
            if let ForHead::Pat(pat) = &looping.left {
                assigned_by(pat, out);
            }
            assigned_in(&looping.body, out);
        }
        _ => {}
    }
}

/// The names and the properties the pattern an assignment writes to gives a value.
fn assigned_by_target(pattern: &AssignTargetPat, out: &mut Vec<String>) {
    match pattern {
        AssignTargetPat::Array(array) => assigned_by(&Pat::Array(array.clone()), out),
        AssignTargetPat::Object(object) => assigned_by(&Pat::Object(object.clone()), out),
        AssignTargetPat::Invalid(_) => {}
    }
}

/// The names and the properties a pattern assigns.
fn assigned_by(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(binding) => out.push(binding.id.sym.to_string()),
        Pat::Expr(target) => match without_assertions(target) {
            Expr::Ident(ident) => out.push(ident.sym.to_string()),
            Expr::Member(member) => out.extend(written_path(member).map(|(root, path)| format!("{root}{PATH}{path}"))),
            _ => {}
        },
        Pat::Array(array) => array.elems.iter().flatten().for_each(|element| assigned_by(element, out)),
        Pat::Assign(assign) => assigned_by(&assign.left, out),
        Pat::Rest(rest) => assigned_by(&rest.arg, out),
        Pat::Object(object) => {
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(pair) => assigned_by(&pair.value, out),
                    ObjectPatProp::Assign(own) => out.push(own.key.id.sym.to_string()),
                    ObjectPatProp::Rest(rest) => assigned_by(&rest.arg, out),
                }
            }
        }
        Pat::Invalid(_) => {}
    }
}

/// The name or the property an assignment gives a value.
fn assigned_target(target: &rtc_swc::ast::AssignTarget) -> Option<String> {
    use rtc_swc::ast::{AssignTarget, SimpleAssignTarget};
    match target {
        AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => Some(binding.id.sym.to_string()),
        AssignTarget::Simple(SimpleAssignTarget::Member(member)) => {
            written_path(member).map(|(root, path)| format!("{root}{PATH}{path}"))
        }
        _ => None,
    }
}

pub(crate) fn assigned_in_expr(expr: &Expr, out: &mut Vec<String>) {
    use rtc_swc::ast::{MemberProp, PropOrSpread};
    match expr {
        Expr::Assign(assign) => {
            out.extend(assigned_target(&assign.left));
            if let rtc_swc::ast::AssignTarget::Pat(pattern) = &assign.left {
                assigned_by_target(pattern, out);
            }
            assigned_in_expr(&assign.right, out);
        }
        Expr::Update(update) => {
            if let Expr::Ident(ident) = update.arg.as_ref() {
                out.push(ident.sym.to_string());
            }
        }
        Expr::Bin(binary) => {
            assigned_in_expr(&binary.left, out);
            assigned_in_expr(&binary.right, out);
        }
        Expr::Unary(unary) => assigned_in_expr(&unary.arg, out),
        Expr::Paren(paren) => assigned_in_expr(&paren.expr, out),
        Expr::Seq(seq) => seq.exprs.iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::Cond(cond) => [&cond.test, &cond.cons, &cond.alt].into_iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::Call(call) => {
            if let rtc_swc::ast::Callee::Expr(callee) = &call.callee {
                assigned_in_expr(callee, out);
            }
            call.args.iter().for_each(|a| assigned_in_expr(&a.expr, out));
        }
        Expr::Member(member) => {
            assigned_in_expr(&member.obj, out);
            if let MemberProp::Computed(computed) = &member.prop {
                assigned_in_expr(&computed.expr, out);
            }
        }
        Expr::Array(array) => array.elems.iter().flatten().for_each(|e| assigned_in_expr(&e.expr, out)),
        Expr::Object(object) => {
            for prop in &object.props {
                if let PropOrSpread::Prop(prop) = prop
                    && let rtc_swc::ast::Prop::KeyValue(kv) = prop.as_ref()
                {
                    assigned_in_expr(&kv.value, out);
                }
            }
        }
        Expr::Tpl(template) => template.exprs.iter().for_each(|e| assigned_in_expr(e, out)),
        Expr::TsAs(e) => assigned_in_expr(&e.expr, out),
        Expr::TsNonNull(e) => assigned_in_expr(&e.expr, out),
        Expr::TsSatisfies(e) => assigned_in_expr(&e.expr, out),
        _ => {}
    }
}

impl Checker {
    /// At the head of a loop, a name that a turn assigns may hold any value of its declared type: its narrowing from
    /// before the loop is dropped inside it.
    pub(crate) fn widen_loop_assignments(&mut self, turn: &crate::loop_types::Turn<'_>) {
        let mut names = Vec::new();
        assigned_in(turn.body, &mut names);
        turn.test.iter().chain(&turn.update).for_each(|expr| assigned_in_expr(expr, &mut names));
        let mut facts: Vec<Fact> = Vec::new();
        let mut entered: Vec<crate::loop_types::Entered> = Vec::new();
        for index in self.assigned_symbols(&names) {
            let Some(before) = self.narrowed(index) else { continue };
            let declared = self.symbols[index].ty;
            let open = self.needs_assignment(index);
            let ty = if open { self.types.union(&[declared, well_known::UNDEFINED]) } else { declared };
            if !open && names.contains(&self.symbols[index].name) {
                entered.push((index, self.symbols[index].name.clone(), before));
            }
            facts.push((index, ty));
        }
        if !facts.is_empty() {
            self.push_facts(facts);
        }
        let known = self.loop_facts(&entered, turn);
        if !known.is_empty() {
            self.push_facts(known);
        }
        self.enter_growing_loop(turn.body);
    }
}

/// The root of a property path that reads `this`, which no name can spell.
const THIS: &str = "this";

/// An expression without the parentheses and the `!` around it.
pub(crate) fn without_assertions(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => without_assertions(&paren.expr),
        Expr::TsNonNull(non_null) => without_assertions(&non_null.expr),
        other => other,
    }
}

/// Whether an assignment with `op` leaves its target with the value of one of its operands: `=` and the logical ones.
fn is_plain_or_logical(op: rtc_swc::ast::AssignOp) -> bool {
    use rtc_swc::ast::AssignOp;
    matches!(op, AssignOp::Assign | AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign)
}

/// An expression without the parentheses around it.
pub(crate) fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => unparenthesized(&paren.expr),
        other => other,
    }
}

/// The root and the path of the property `member` reads, as [`Checker::member_path`] gives them, with a name that is a
/// key left as it is written.
fn written_path(member: &rtc_swc::ast::MemberExpr) -> Option<(String, String)> {
    let name = match &member.prop {
        rtc_swc::ast::MemberProp::Ident(name) => name.sym.to_string(),
        rtc_swc::ast::MemberProp::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(Lit::Str(key)) => key.value.to_string_lossy().into_owned(),
            Expr::Lit(Lit::Num(index)) => format!("[{}]", index.value),
            Expr::Ident(key) => format!("[{}]", key.sym),
            _ => return None,
        },
        rtc_swc::ast::MemberProp::PrivateName(name) => format!("#{}", name.name),
    };
    match without_assertions(&member.obj) {
        Expr::Ident(root) => Some((root.sym.to_string(), name)),
        Expr::This(_) => Some((THIS.to_owned(), name)),
        inner => {
            let (root, path) = written_path(property_read(inner)?)?;
            Some((root, format!("{path}.{name}")))
        }
    }
}

/// Where each name the statements assign is assigned last, as the functions made after it see it: an assignment inside
/// another statement counts at its end, and one inside a function at no known point.
pub(crate) fn last_assignments(stmts: &[rtc_swc::ast::Stmt]) -> HashMap<String, BytePos> {
    let mut found = LastAssignments::default();
    for stmt in stmts {
        found.stmt(stmt);
    }
    found.last
}

/// The same for the names a module assigns; what it exports by name another module may read at any time.
pub(crate) fn last_assignments_of_module(module: &rtc_swc::ast::Module) -> HashMap<String, BytePos> {
    let mut found = LastAssignments::default();
    crate::walk::walk_module(&mut found, module);
    for item in &module.body {
        let ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) = item else { continue };
        for specifier in export.specifiers.iter().filter(|_| export.src.is_none()) {
            if let ExportSpecifier::Named(named) = specifier
                && let ModuleExportName::Ident(name) = &named.orig
            {
                found.last.insert(name.sym.to_string(), BytePos(u32::MAX));
            }
        }
    }
    found.last
}

/// The same for the names the test, the update and the body of a `for` assign.
pub(crate) fn last_assignments_of_loop(looping: &rtc_swc::ast::ForStmt) -> HashMap<String, BytePos> {
    let mut found = LastAssignments::default();
    looping.test.iter().chain(&looping.update).for_each(|expr| found.expr(expr));
    found.stmt(&looping.body);
    found.last
}

/// The walk of [`last_assignments`].
#[derive(Default)]
struct LastAssignments {
    last: HashMap<String, BytePos>,
    /// Where the outermost statement being walked ends, or the end of time in a function.
    end: Option<BytePos>,
}

impl LastAssignments {
    /// Walks with every assignment at `end`, unless something around already counts further on.
    fn until(&mut self, end: BytePos, walk: impl FnOnce(&mut Self)) {
        let around = self.end;
        self.end = Some(around.map_or(end, |around| around.max(end)));
        walk(self);
        self.end = around;
    }

    /// Walks a function, where what is assigned to its own variables, `own`, is not of the code around it.
    fn inside(&mut self, own: &OwnNames, walk: impl FnOnce(&mut Self)) {
        let mut inner = Self { last: HashMap::new(), end: Some(BytePos(u32::MAX)) };
        walk(&mut inner);
        self.last.extend(inner.last.into_iter().filter(|(name, _)| !own.0.contains(name)));
    }
}

/// The names of the parameters and the variables of a function, those of the functions in it apart.
#[derive(Default)]
struct OwnNames(Vec<String>);

impl OwnNames {
    fn add(&mut self, pat: &Pat) {
        let mut names = Vec::new();
        crate::patterns::pattern_names(pat, &mut names);
        self.0.extend(names.into_iter().map(|(name, _)| name));
    }
}

impl<'a> Visit<'a> for OwnNames {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            var.decls.iter().for_each(|declarator| self.add(&declarator.name));
        }
    }

    fn expr(&mut self, _: &'a Expr) {}
}

impl<'a> Visit<'a> for LastAssignments {
    fn stmt(&mut self, stmt: &'a rtc_swc::ast::Stmt) {
        use rtc_swc::ast::Stmt;
        match stmt {
            Stmt::Block(_) | Stmt::Labeled(_) | Stmt::Return(_) | Stmt::Throw(_) => walk_stmt(self, stmt),
            _ => self.until(stmt.span().hi, |found| walk_stmt(found, stmt)),
        }
    }

    fn function(&mut self, function: &'a rtc_swc::ast::Function) {
        let mut own = OwnNames::default();
        function.params.iter().for_each(|param| own.add(&param.pat));
        function.body.iter().flat_map(|body| &body.stmts).for_each(|stmt| own.stmt(stmt));
        self.inside(&own, |found| crate::walk::walk_function(found, function));
    }

    fn expr(&mut self, expr: &'a Expr) {
        use rtc_swc::ast::{AssignTarget, SimpleAssignTarget};
        let assigned = match expr {
            Expr::Arrow(arrow) => {
                let mut own = OwnNames::default();
                arrow.params.iter().for_each(|param| own.add(param));
                if let rtc_swc::ast::ArrowFunctionBody::FunctionBody(body) = &*arrow.body {
                    body.stmts.iter().for_each(|stmt| own.stmt(stmt));
                }
                self.inside(&own, |found| crate::walk::walk_expr(found, expr));
                return;
            }
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => Some((&binding.id.sym, assign.span.lo)),
                _ => None,
            },
            Expr::Update(update) => match update.arg.as_ref() {
                Expr::Ident(name) => Some((&name.sym, update.span.lo)),
                _ => None,
            },
            _ => None,
        };
        if let Some((name, at)) = assigned {
            let at = self.end.unwrap_or(at);
            let last = self.last.entry(name.to_string()).or_insert(at);
            *last = (*last).max(at);
        }
        crate::walk::walk_expr(self, expr);
    }
}
