//! Reads the patterns a function destructures values with, and the targets it assigns to.

use rtc_swc::ast::{AssignTarget, AssignTargetPat, Expr, ObjectPatProp, Pat, SimpleAssignTarget};

use crate::escape::graph::Var;
use crate::escape::lower::Lower;
use crate::escape::ops::{AllocationKind, Op};
use crate::model::{pattern_names, peel};

impl<'p> Lower<'_, 'p> {
    /// Gives `value` to the variable `ident` declares or names. A name with no variable is one of the library, or an
    /// error of the program: what it gets lives as long as the core.
    fn give(&mut self, ident: &rtc_swc::ast::Ident, value: Option<Var>) {
        let declared = self.model.declared(self.file, ident);
        let Some(symbol) = declared.or_else(|| self.model.symbol(self.file, ident)) else {
            return self.keep_in_module(value);
        };
        let var = self.symbol(symbol);
        if let Some(value) = value {
            self.push(Op::Flow(value, var));
        }
    }

    /// Gives the names of `pat` the parts of `value`.
    pub fn pattern(&mut self, pat: &'p Pat, value: Option<Var>) {
        match pat {
            Pat::Ident(binding) => self.give(&binding.id, value),
            Pat::Array(array) => {
                self.array_pattern(array, value);
            }
            Pat::Object(object) => self.object_pattern(object, value),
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

    fn object_pattern(&mut self, object: &'p rtc_swc::ast::ObjectPat, value: Option<Var>) {
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let names = pattern_names(self.model, self.file, &kv.key);
                    let member = value.map(|v| self.read_member(v, None, &names));
                    self.pattern(&kv.value, member);
                }
                ObjectPatProp::Assign(assign) => {
                    let names = [assign.key.id.sym.to_string()];
                    let mut parts: Vec<Var> = value.map(|v| self.read_member(v, None, &names)).into_iter().collect();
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
        match peel(expr) {
            Expr::Ident(ident) => self.give(ident, value),
            Expr::Member(member) => self.write_member(member, value),
            _ => {}
        }
    }

    pub fn assign(&mut self, target: &'p AssignTarget, value: Option<Var>) {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Ident(name)) => self.give(&name.id, value),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.write_member(member, value),
            AssignTarget::Simple(SimpleAssignTarget::SuperProp(property)) => {
                let names: Vec<String> = self.model.super_name(self.file, &property.prop).into_iter().collect();
                self.store_member(self.this, None, &names, value);
            }
            AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => self.assign_expr(&e.expr, value),
            AssignTarget::Simple(SimpleAssignTarget::TsAs(e)) => self.assign_expr(&e.expr, value),
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(e)) => self.assign_expr(&e.expr, value),
            AssignTarget::Simple(SimpleAssignTarget::TsSatisfies(e)) => self.assign_expr(&e.expr, value),
            AssignTarget::Pat(AssignTargetPat::Array(array)) => {
                self.array_pattern(array, value);
            }
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.object_pattern(object, value),
            _ => {}
        }
    }

    fn write_member(&mut self, member: &'p rtc_swc::ast::MemberExpr, value: Option<Var>) {
        if let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
        let ty = self.type_of(&member.obj);
        let Some(object) = self.expr(&member.obj) else { return };
        self.store_member(object, ty, &self.model.member_names(self.file, &member.prop), value);
    }
}
