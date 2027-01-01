//! The reads and the writes of a member of an object, which may run an accessor.

use rtc_types::intern::TypeId;

use crate::escape::forms::Form;
use crate::escape::graph::Var;
use crate::escape::lower::Lower;
use crate::escape::ops::{Argument, CallOp, CalleeOp, Join, Member, Op};
use crate::model::FunctionKind;

impl Lower<'_, '_> {
    /// The value of the member `name` of `object`, which may be an accessor.
    pub fn read_member(&mut self, object: Var, ty: Option<TypeId>, names: &[String]) -> Var {
        let into = self.var();
        let is_unset = !names.is_empty() && names.iter().all(|name| self.facts.is_unset(name));
        if !is_unset && self.may_hold(names) {
            self.push(Op::Load { object, into });
        }
        for name in names.iter().filter(|n| self.facts.is_accessor(n)) {
            self.access(object, ty, name, FunctionKind::Getter, Vec::new(), into);
        }
        for method in names.iter().flat_map(|n| self.facts.methods(self.model, ty, n, FunctionKind::Method)) {
            self.push(Op::Function(into, method));
        }
        into
    }

    /// The own values of `object`, as a copy reads them: those it holds, and what its getters give.
    pub fn own_values(&mut self, object: Var) -> Var {
        let into = self.load(object);
        if self.facts.has_held_accessors() {
            let (this, thrown, join) = (Some(object), self.thrown, Join::Floating);
            let callees = vec![CalleeOp::Value(into)];
            self.push(Op::Call(CallOp {
                callees,
                this,
                arguments: Vec::new(),
                rest: None,
                named: None,
                result: into,
                thrown,
                join,
                member: Member::Getter,
                form: Form::Any,
                node: None,
            }));
        }
        into
    }

    /// `object.name = value`.
    pub fn store_member(&mut self, object: Var, ty: Option<TypeId>, names: &[String], value: Option<Var>) {
        if self.may_hold(names) {
            self.push_store(value, object);
        }
        for name in names.iter().filter(|n| self.facts.is_accessor(n)) {
            let value = value.unwrap_or_else(|| self.var());
            let (arguments, result) = (vec![Argument { value, spread: false, ty: None }], self.var());
            self.access(object, ty, name, FunctionKind::Setter, arguments, result);
        }
    }

    /// Whether an object may hold a value under one of `names`, or under any name when there is none: an accessor no
    /// object holds a value under is only the calls of its functions.
    fn may_hold(&self, names: &[String]) -> bool {
        names.is_empty() || names.iter().any(|n| !self.facts.is_accessor(n) || self.facts.is_stored(n))
    }

    /// The call of the accessors `name` may be on `object`.
    fn access(
        &mut self,
        object: Var,
        ty: Option<TypeId>,
        name: &str,
        kind: FunctionKind,
        arguments: Vec<Argument>,
        result: Var,
    ) {
        let mut functions = self.facts.methods(self.model, ty, name, kind);
        // A class goes wherever an object with its static members does.
        functions.extend(self.facts.static_accessors(self.model, name, kind));
        let mut callees = vec![CalleeOp::Functions(functions)];
        if self.facts.is_held_accessor_in(self.model, ty, name) {
            let held = self.load(object);
            callees.push(CalleeOp::Value(held));
        }
        let (this, thrown) = (Some(object), self.thrown);
        let join = Join::Floating;
        let member = if kind == FunctionKind::Getter { Member::Getter } else { Member::Setter };
        self.push(Op::Call(CallOp {
            callees,
            this,
            named: None,
            arguments,
            rest: None,
            result,
            thrown,
            join,
            member,
            form: Form::Any,
            node: None,
        }));
    }
}
