//! Reads the patterns a function destructures values with, and the targets it assigns to.

use rtc_swc::ast::{
    AssignTarget, AssignTargetPat, Expr, Ident, MemberExpr, MemberProp, ObjectPatProp, Pat, SimpleAssignTarget,
    SuperPropExpr,
};
use rtc_types::intern::TypeId;

use crate::escape::graph::Var;
use crate::escape::lower::Lower;
use crate::escape::ops::{AllocationKind, Op};
use crate::model::{pattern_names, peel};

/// What an assignment writes, which some operators read first.
pub(crate) enum Target<'p> {
    Name(&'p Ident),
    Member { object: Var, ty: Option<TypeId>, names: Vec<String> },
}

impl<'p> Lower<'_, 'p> {
    /// Gives `value` to the variable `ident` declares or names. A name with no variable is one of the library, or an
    /// error of the program: what it gets lives as long as the core.
    fn give(&mut self, ident: &Ident, value: Option<Var>) {
        let declared = self.model.declared(self.file, ident);
        let Some(symbol) = declared.or_else(|| self.model.symbol(self.file, ident)) else {
            return self.keep_in_module(value);
        };
        let var = self.symbol(symbol);
        if let Some(value) = value {
            self.push(Op::Flow(value, var));
        }
    }

    /// Gives the names of `pat` the parts of `value`, which the expression `source` gives.
    pub fn pattern_of(&mut self, pat: &'p Pat, value: Option<Var>, source: Option<&Expr>) {
        match pat {
            Pat::Object(object) => self.object_pattern(object, value, source.and_then(|source| self.type_of(source))),
            _ => self.pattern(pat, value),
        }
    }

    /// Gives the names of `pat` the parts of `value`, whose type is not known.
    pub fn pattern(&mut self, pat: &'p Pat, value: Option<Var>) {
        match pat {
            Pat::Ident(binding) => self.give(&binding.id, value),
            Pat::Array(array) => {
                self.array_pattern(array, value);
            }
            Pat::Object(object) => self.object_pattern(object, value, None),
            Pat::Assign(assign) => {
                let whole = self.var();
                for value in [value, self.expr(&assign.right)].into_iter().flatten() {
                    self.push(Op::Flow(value, whole));
                }
                self.pattern(&assign.left, Some(whole));
            }
            Pat::Rest(rest) => self.pattern(&rest.arg, value),
            Pat::Expr(expr) => self.assign_expr(expr, value),
            Pat::Invalid(_) => {}
        }
    }

    fn array_pattern(&mut self, array: &'p rtc_swc::ast::ArrayPat, value: Option<Var>) {
        let ty = self.model.program.array_pattern_at(self.file, array.span);
        let held = value.map(|v| self.iterated(v, ty));
        for element in array.elems.iter().flatten() {
            self.element_pattern(element, held, AllocationKind::Array);
        }
    }

    /// One element of a pattern: a rest one is a new object with what is left.
    fn element_pattern(&mut self, target: &'p Pat, value: Option<Var>, kind: AllocationKind) {
        let Pat::Rest(rest) = target else { return self.pattern(target, value) };
        let made = self.site(self.node(rest), kind);
        if let Some(value) = value {
            self.push(Op::Store { value, object: made });
        }
        self.pattern(&rest.arg, Some(made));
    }

    fn object_pattern(&mut self, object: &'p rtc_swc::ast::ObjectPat, value: Option<Var>, ty: Option<TypeId>) {
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let names = pattern_names(self.model, self.file, &kv.key);
                    let member = value.map(|v| self.read_member(v, ty, &names));
                    self.pattern(&kv.value, member);
                }
                ObjectPatProp::Assign(assign) => {
                    let names = [assign.key.id.sym.to_string()];
                    let mut parts: Vec<Var> = value.map(|v| self.read_member(v, ty, &names)).into_iter().collect();
                    parts.extend(assign.value.as_deref().and_then(|e| self.expr(e)));
                    self.give(&assign.key.id, None);
                    for part in parts {
                        self.give(&assign.key.id, Some(part));
                    }
                }
                ObjectPatProp::Rest(rest) => {
                    let held = value.map(|v| self.own_values(v));
                    let made = self.site(self.node(rest), AllocationKind::Object);
                    if let Some(value) = held {
                        self.push(Op::Store { value, object: made });
                    }
                    self.pattern(&rest.arg, Some(made));
                }
            }
        }
    }

    /// Gives `value` to what `expr` names.
    fn assign_expr(&mut self, expr: &'p Expr, value: Option<Var>) {
        if let Some(target) = self.target_of(expr) {
            self.write(&target, value);
        }
    }

    /// Gives `value`, which the expression `source` gives, to `target`.
    pub fn assign(&mut self, target: &'p AssignTarget, value: Option<Var>, source: &Expr) {
        match target {
            AssignTarget::Simple(simple) => {
                if let Some(target) = self.target(simple) {
                    self.write(&target, value);
                }
            }
            AssignTarget::Pat(AssignTargetPat::Array(array)) => self.array_pattern(array, value),
            AssignTarget::Pat(AssignTargetPat::Object(object)) => {
                self.object_pattern(object, value, self.type_of(source));
            }
            AssignTarget::Pat(AssignTargetPat::Invalid(_)) => {}
        }
    }

    /// What `target` names, with its object evaluated.
    pub fn target(&mut self, target: &'p SimpleAssignTarget) -> Option<Target<'p>> {
        match target {
            SimpleAssignTarget::Ident(name) => Some(Target::Name(&name.id)),
            SimpleAssignTarget::Member(member) => self.member_target(member),
            SimpleAssignTarget::SuperProp(property) => Some(self.super_target(property)),
            SimpleAssignTarget::Paren(e) => self.target_of(&e.expr),
            SimpleAssignTarget::TsAs(e) => self.target_of(&e.expr),
            SimpleAssignTarget::TsNonNull(e) => self.target_of(&e.expr),
            SimpleAssignTarget::TsSatisfies(e) => self.target_of(&e.expr),
            SimpleAssignTarget::TsTypeAssertion(e) => self.target_of(&e.expr),
            SimpleAssignTarget::TsInstantiation(e) => self.target_of(&e.expr),
            SimpleAssignTarget::OptChain(_) | SimpleAssignTarget::Invalid(_) => None,
        }
    }

    /// The same for an expression.
    pub fn target_of(&mut self, expr: &'p Expr) -> Option<Target<'p>> {
        match peel(expr) {
            Expr::Ident(ident) => Some(Target::Name(ident)),
            Expr::Member(member) => self.member_target(member),
            Expr::SuperProp(property) => Some(self.super_target(property)),
            _ => None,
        }
    }

    fn member_target(&mut self, member: &'p MemberExpr) -> Option<Target<'p>> {
        if let MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
        let ty = self.type_of(&member.obj);
        let object = self.object_of(member)?;
        Some(Target::Member { object, ty, names: self.model.member_names(self.file, &member.prop) })
    }

    fn super_target(&self, property: &SuperPropExpr) -> Target<'p> {
        let names = self.model.super_name(self.file, &property.prop).into_iter().collect();
        Target::Member { object: self.this, ty: None, names }
    }

    /// The value that `target` has.
    pub fn read(&mut self, target: &Target<'p>) -> Option<Var> {
        match target {
            Target::Name(ident) => self.name(ident),
            Target::Member { object, ty, names } => Some(self.read_member(*object, *ty, names)),
        }
    }

    /// Gives `value` to `target`: a setter runs also for a value that is no reference.
    pub fn write(&mut self, target: &Target<'p>, value: Option<Var>) {
        match target {
            Target::Name(ident) => self.give(ident, value),
            Target::Member { object, ty, names } => self.store_member(*object, *ty, names, value),
        }
    }
}
