//! The members every function has (019 FR-007): `length` and `name`, and `call`, `apply` and `bind`, whose types come
//! from the parameters and the result of the function.

use rtc_swc::ast::MemberExpr;

use crate::binder::Checker;
use crate::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};

impl Interner {
    /// The type of the member `name` of a function with the call signatures `calls`, `None` when it has no such member.
    /// The methods are those of its last signature. A class has no signature: it is not called without `new`.
    pub(crate) fn function_member(&mut self, calls: &[Signature], name: &str) -> Option<TypeId> {
        match (name, calls.last()) {
            ("length", _) => Some(well_known::NUMBER),
            ("name", _) => Some(well_known::STRING),
            ("call", Some(last)) => {
                let own = self.without_type_params(last);
                Some(self.method(vec![called(receiver(&own), own.params, own.ret)]))
            }
            ("apply", Some(last)) => {
                let own = self.without_type_params(last);
                let optional = own.params.iter().all(|param| param.optional || param.rest);
                let ty = self.tuple_of_params(&own.params);
                let args = Parameter { name: "argArray".to_owned(), ty, optional, rest: false };
                Some(self.method(vec![called(receiver(&own), vec![args], own.ret)]))
            }
            ("bind", Some(last)) => {
                let bound = self.bound(last);
                Some(self.method(bound))
            }
            ("call" | "apply" | "bind" | "prototype", _) => Some(well_known::ERROR),
            _ => None,
        }
    }

    fn method(&mut self, calls: Vec<Signature>) -> TypeId {
        self.intern(Type::Object { properties: Vec::new(), calls })
    }

    /// The signatures of `bind`: one for each number of arguments that a call can give before the function has them
    /// all.
    fn bound(&mut self, signature: &Signature) -> Vec<Signature> {
        let this = receiver(signature);
        let own = self.without_type_params(signature);
        let whole = self.method(vec![Signature { this: None, ..own.clone() }]);
        let mut out = vec![called(this.clone(), Vec::new(), whole)];
        for count in 1..=own.params.len() {
            let (given, left) = own.params.split_at(count);
            // A rest parameter takes the values given here and those of each call.
            let left = if given[count - 1].rest { &own.params[count - 1..] } else { left };
            let ret = self.method(vec![Signature::new(left.to_vec(), own.ret)]);
            let given = given.iter().map(|param| Parameter { optional: false, ..param.clone() });
            out.push(called(this.clone(), given.collect(), ret));
        }
        out
    }

    /// The signature with the constraint of each of its type parameters in its place, or `unknown`: the call of the
    /// member infers nothing for them.
    fn without_type_params(&mut self, signature: &Signature) -> Signature {
        if signature.type_params.is_empty() {
            return signature.clone();
        }
        let known: Vec<(u32, TypeId)> = signature
            .type_params
            .iter()
            .map(|param| (*param, self.constraint(*param).unwrap_or(well_known::UNKNOWN)))
            .collect();
        let plain = Signature { type_params: Vec::new(), ..signature.clone() };
        self.substitute_signature(&plain, &known)
    }
}

impl Checker {
    /// Records the type arguments of the generic function `object` whose member `name` is `call`, `apply` or `bind`:
    /// what the call of the member passes to it tells nothing about them.
    pub(crate) fn record_method_receiver(&mut self, member: &MemberExpr, object: TypeId, name: &str) {
        if !matches!(name, "call" | "apply" | "bind") {
            return;
        }
        let Type::Object { calls, .. } = self.types.get(object).clone() else { return };
        let Some(generic) = calls.last().filter(|call| !call.type_params.is_empty()) else { return };
        let plain = self.types.without_type_params(generic);
        let plain = self.types.method(vec![plain]);
        self.record_function_value(&member.obj, object, plain);
    }
}

/// The parameter for the receiver of a function.
fn receiver(signature: &Signature) -> Parameter {
    let ty = signature.this.unwrap_or(well_known::UNKNOWN);
    Parameter { name: "thisArg".to_owned(), ty, optional: false, rest: false }
}

/// A method that takes `this` and `params`.
fn called(this: Parameter, params: Vec<Parameter>, ret: TypeId) -> Signature {
    Signature { method: true, ..Signature::new([this].into_iter().chain(params).collect(), ret) }
}
