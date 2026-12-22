//! The `this` parameter of a signature (007 FR-001): what it asks of the value a call has before the dot (TS2684).

use rtc_swc::ast::{Expr, Function, TsFnParam, TsType};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Receiver, Signature, Type, TypeId, well_known};
use crate::optional_chains::property_read;

impl Checker {
    /// The type of the `this` parameter a signature lists first, if it does.
    pub(crate) fn this_of(&mut self, params: &[TsFnParam]) -> Option<Receiver> {
        let TsFnParam::Ident(binding) = params.first()? else { return None };
        let annotation = binding.type_ann.as_ref().filter(|_| &*binding.id.sym == "this")?;
        Some(self.receiver(&annotation.type_ann))
    }

    /// The type of the `this` parameter of a function, if it has one.
    pub(crate) fn this_parameter(&mut self, function: &Function) -> Option<Receiver> {
        let annotation = function.this_param.as_ref()?.type_ann.as_ref()?;
        Some(self.receiver(&annotation.type_ann))
    }

    fn receiver(&mut self, annotation: &TsType) -> Receiver {
        if matches!(annotation, TsType::TsThisType(_)) {
            Receiver::Own
        } else {
            Receiver::Type(self.resolve(annotation))
        }
    }

    /// The type `ty` of a function expression, with the `this` parameter it declares.
    pub(crate) fn with_receiver(&mut self, ty: TypeId, function: &Function) -> TypeId {
        let this = self.this_parameter(function);
        match self.types.get(ty).clone() {
            Type::Object { properties, mut calls } if this.is_some() && calls.len() == 1 => {
                calls[0].this = this;
                self.types.intern(Type::Object { properties, calls })
            }
            _ => ty,
        }
    }

    /// Whether what the call at `span` has before the dot fits the `this` parameter of what it calls, `void` for a
    /// call that has nothing there; TS2684 when it does not.
    pub(crate) fn check_receiver(&mut self, span: Span, callee: &Expr, signature: &Signature) -> bool {
        let object = property_read(callee).map(|member| member.obj.as_ref());
        // The current instance is what `super.method()` is called on.
        if matches!(crate::flow::unparenthesized(callee), Expr::SuperProp(_)) {
            return true;
        }
        let (given, at) = match object {
            Some(object) => {
                let ty = self.ir.type_of(self.file, object).unwrap_or(well_known::ERROR);
                (self.non_null(ty), object.span())
            }
            None => (well_known::VOID, span),
        };
        for wanted in self.wanted_receivers(callee, given, signature) {
            if wanted != well_known::VOID && !self.assignable(given, wanted) {
                if self.lacks_property(given, wanted) {
                    let message = self.not_assignable(given, wanted, false);
                    self.report(codes::NOT_ASSIGNABLE, at, message);
                    return false;
                }
                let (shown, asked) = (self.types.display(given), self.types.display(wanted));
                let message = format!(
                    "The 'this' context of type '{shown}' is not assignable to method's 'this' of type '{asked}'."
                );
                self.report_official(2684, at, message);
                return false;
            }
        }
        true
    }

    /// Whether an object of type `given` has no property that `wanted` asks for.
    fn lacks_property(&mut self, given: TypeId, wanted: TypeId) -> bool {
        let (given, wanted) = (self.types.expand(given), self.types.expand(wanted));
        let (Type::Object { .. }, Type::Object { properties, .. }) = (self.types.get(given), self.types.get(wanted))
        else {
            return false;
        };
        let asked = properties.iter().filter(|p| !p.optional && !crate::intern::is_signature_key(&p.name));
        asked.map(|p| p.name.clone()).collect::<Vec<_>>().iter().any(|name| self.property(given, name).is_none())
    }

    /// What the function called needs before the dot: of a method of a union, what the method of each member needs.
    fn wanted_receivers(&mut self, callee: &Expr, given: TypeId, signature: &Signature) -> Vec<TypeId> {
        let Some(rtc_swc::ast::MemberProp::Ident(name)) = property_read(callee).map(|member| &member.prop) else {
            return self.wanted_receiver(signature, given).into_iter().collect();
        };
        let object = self.types.expand(given);
        let Type::Union(members) = self.types.get(object).clone() else {
            return self.wanted_receiver(signature, given).into_iter().collect();
        };
        let mut wanted = Vec::new();
        for member in members {
            let method = self.property(member, &name.sym).and_then(|ty| self.first_signature(ty));
            wanted.extend(method.and_then(|method| self.wanted_receiver(&method, member)));
        }
        wanted
    }

    /// What `signature`, read from a value of type `own`, needs before the dot; nothing when its own type parameters
    /// say it, since the call infers them.
    fn wanted_receiver(&self, signature: &Signature, own: TypeId) -> Option<TypeId> {
        match signature.this? {
            Receiver::Own => Some(own),
            Receiver::Type(ty) => (!self.types.mentions_any(ty, &signature.type_params)).then_some(ty),
        }
    }
}
