//! The overloads of a function against its implementation (TS2394).

use rtc_swc::ast::{ClassMember, Function};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::class_overloads::WrittenMethod;
use crate::intern::{Signature, TypeId, well_known};

impl Checker {
    /// TS2394 at the first of the declarations of one function, each with its name, that the last one, which has the
    /// body, does not implement.
    pub(crate) fn check_overloads_fit(&mut self, declared: &[(&Function, Span)]) {
        let Some(((last, _), overloads)) = declared.split_last() else { return };
        if last.body.is_none() || overloads.is_empty() {
            return;
        }
        let implementation = self.erased(last);
        for (overload, name) in overloads.iter().filter(|(function, _)| function.body.is_none()) {
            let overload = self.erased(overload);
            if !self.implements(&implementation, &overload) {
                self.report_unfit_overload(*name);
                return;
            }
        }
    }

    /// [`Self::check_overloads_fit`] for the methods of a class.
    pub(crate) fn check_method_overloads_fit(&mut self, body: &[ClassMember]) {
        let method = |member: &ClassMember| match member {
            ClassMember::Method(method) => self.class_key_name(&method.key).map(|name| (name, method.is_static)),
            ClassMember::PrivateMethod(method) => Some((format!("#{}", method.key.name), method.is_static)),
            _ => None,
        };
        let names: Vec<Option<(String, bool)>> = body.iter().map(method).collect();
        let mut start = 0;
        for run in names.chunk_by(|a, b| a.is_some() && a == b) {
            let members = &body[start..start + run.len()];
            start += run.len();
            let written = members.iter().filter_map(WrittenMethod::of);
            let declared: Vec<(&Function, Span)> = written.map(|method| (method.function, method.at)).collect();
            self.check_overloads_fit(&declared);
        }
    }

    /// The same for the constructors `body` declares, of the class `id`.
    pub(crate) fn check_constructor_overloads_fit(&mut self, id: u32, body: &[ClassMember]) {
        let bodiless = |member: &ClassMember| match member {
            ClassMember::Constructor(constructor) if constructor.body.is_none() => Some(constructor.key.span()),
            _ => None,
        };
        let is_implementation =
            |member: &ClassMember| matches!(member, ClassMember::Constructor(c) if c.body.is_some());
        if !body.iter().any(is_implementation) {
            return;
        }
        let info = &self.classes[id as usize];
        let (implementation, overloads) = (info.construct.clone(), info.overloads.clone());
        let any: Vec<(u32, TypeId)> =
            implementation.type_params.iter().map(|param| (*param, well_known::ERROR)).collect();
        let mut erased = |call: &Signature| {
            let call = Signature { type_params: Vec::new(), ret: well_known::VOID, ..call.clone() };
            self.types.substitute_signature(&call, &any)
        };
        let implementation = erased(&implementation);
        let overloads: Vec<Signature> = overloads.iter().map(erased).collect();
        for (overload, name) in overloads.iter().zip(body.iter().filter_map(bodiless)) {
            if !self.implements(&implementation, overload) {
                self.report_unfit_overload(name);
                return;
            }
        }
    }

    fn report_unfit_overload(&mut self, at: Span) {
        let message = "This overload signature is not compatible with its implementation signature.";
        self.report_official(2394, at, message.to_owned());
    }

    /// The signature of `function` with `any` in the place of its type parameters.
    fn erased(&mut self, function: &Function) -> Signature {
        let signature = self.first_call(function);
        let any: Vec<(u32, TypeId)> = signature.type_params.iter().map(|param| (*param, well_known::ERROR)).collect();
        self.types.substitute_signature(&Signature { type_params: Vec::new(), ..signature }, &any)
    }

    /// Whether `implementation` can answer the calls of `overload`: its parameters and its result relate to those of
    /// the overload in one direction or the other, a `void` result to any, and it asks for no more arguments.
    fn implements(&mut self, implementation: &Signature, overload: &Signature) -> bool {
        if overload.ret != well_known::VOID && !self.relates(implementation.ret, overload.ret) {
            return false;
        }
        if overload.max_args().is_some_and(|most| implementation.min_args() > most) {
            return false;
        }
        let count = implementation.params.len().max(overload.params.len());
        (0..count).all(|at| {
            let (own, asked) = (self.taken_at(implementation, at), self.taken_at(overload, at));
            own.zip(asked).is_none_or(|(own, asked)| self.relates(own, asked))
        })
    }

    fn relates(&mut self, one: TypeId, other: TypeId) -> bool {
        self.assignable(one, other) || self.assignable(other, one)
    }

    /// The type of the argument `at` of a call of `signature`, if it takes one there.
    fn taken_at(&mut self, signature: &Signature, at: usize) -> Option<TypeId> {
        let param = signature.params.get(at).or_else(|| signature.params.last().filter(|p| p.rest))?;
        Some(if param.rest { self.element_of(param.ty) } else { param.ty })
    }
}
