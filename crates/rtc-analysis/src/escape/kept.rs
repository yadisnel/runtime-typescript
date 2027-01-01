//! What a call keeps of its arguments and what it throws, by the types of what it calls.

use rtc_swc::ast::Expr;
use rtc_types::intern::{Predicate, Type, TypeId, well_known};

use crate::compat::first_taken;
use crate::escape::facts::holds_nothing;
use crate::escape::forms::Form;
use crate::escape::graph::{Level, Reason, Var};
use crate::escape::lower::Lower;
use crate::escape::ops::{Argument, CalleeOp, Op};
use crate::validated::{guard_of, guarded_argument, is_primitive};

impl Lower<'_, '_> {
    /// The form of a call of a value of type `ty`, by the type of its first parameter.
    pub fn form(&self, callees: &[CalleeOp], arguments: &[Argument], ty: TypeId) -> Form {
        let is_value = callees.iter().any(|callee| matches!(callee, CalleeOp::Value(_)));
        if !is_value || arguments.first().is_none_or(|first| first.spread) {
            return Form::Any;
        }
        first_taken(&self.model.program.types, ty).map_or(Form::Any, Form::Taking)
    }

    /// Whether a call gives the text of a value that holds nothing, as `String(4)`: no method of the value runs, so
    /// what `String` throws for the objects of other calls does not come from this one.
    pub fn is_text_of_bare(&self, callees: &[CalleeOp], arguments: &[Argument]) -> bool {
        let [CalleeOp::Functions(ids)] = callees else { return false };
        let is_bare = |argument: &Argument| !argument.spread && holds_nothing(self.model, argument.ty);
        ids.len() == 1 && self.facts.gives_text(ids[0]) && arguments.iter().all(is_bare)
    }

    /// Where what a call throws goes. The text of a value that holds nothing throws nothing of the program, and keeps
    /// none of the `arguments`: it only may give one as its `result`.
    pub fn thrown_by(&mut self, callees: &[CalleeOp], arguments: &mut [Argument], result: Var) -> Var {
        if !self.is_text_of_bare(callees, arguments) {
            return self.thrown;
        }
        for argument in arguments {
            self.push(Op::Flow(argument.value, result));
            argument.value = self.nothing();
        }
        self.var()
    }

    /// Moves to the heap `this`, the object that a function of type `ty` is called on, when the type says what its
    /// `this` is: the object goes to the code of the function.
    pub fn keep_this(&mut self, this: Option<Var>, ty: Option<TypeId>) {
        let (Some(this), Some(ty)) = (this, ty) else { return };
        let types = &self.model.program.types;
        let declares = |member: &TypeId| match types.get(*member) {
            Type::Object { calls, .. } => calls.iter().any(|call| call.this.is_some_and(|ty| ty != well_known::VOID)),
            _ => false,
        };
        if types.members(ty).iter().any(declares) {
            self.push(Op::Raise(this, Level::Core, Reason::UnknownCall, true));
        }
    }

    /// Moves to the heap the argument that a type guard makes a value of its type of: the new one holds what is inside.
    pub fn keep_guarded(&mut self, callee: &Expr, this: Option<Var>, arguments: &[Argument]) {
        self.keep_for_guards(this, arguments);
        let types = &self.model.program.types;
        let Some((at, told)) = guarded_argument(self.model, self.file, callee) else { return };
        let is_open = |ty: &TypeId| matches!(types.get(*ty), Type::Unknown | Type::Param(_));
        let Some(argument) = arguments.get(at) else { return };
        let takes_any = argument.ty.is_none_or(|ty| types.members(ty).iter().any(is_open));
        if takes_any && !types.members(told).iter().all(|ty| is_primitive(types, *ty)) {
            self.push(Op::Raise(argument.value, Level::Core, Reason::Native, true));
        }
    }

    /// The same for a call given a type guard, as `values.filter(isUser)`: what it calls may make one of any value of
    /// the receiver or of the other arguments.
    pub fn keep_for_guards(&mut self, this: Option<Var>, arguments: &[Argument]) {
        let is_guard = |argument: &&Argument| argument.ty.is_some_and(|ty| self.makes_values(ty));
        let (guards, others): (Vec<&Argument>, Vec<&Argument>) = arguments.iter().partition(is_guard);
        if guards.is_empty() {
            return;
        }
        for value in this.into_iter().chain(others.into_iter().map(|argument| argument.value)) {
            self.push(Op::Raise(value, Level::Core, Reason::Native, true));
        }
    }

    /// Whether a function of type `ty` is a type guard that takes a value of no known type for an object of one.
    pub fn makes_values(&self, ty: TypeId) -> bool {
        let types = &self.model.program.types;
        let Some((Predicate { ty: Some(told), .. }, Some(from))) = guard_of(types, ty) else { return false };
        let is_open = |ty: &TypeId| matches!(types.get(*ty), Type::Unknown | Type::Param(_));
        types.members(from).iter().any(is_open) && !types.members(told).iter().all(|ty| is_primitive(types, *ty))
    }
}
