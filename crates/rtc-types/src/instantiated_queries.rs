//! `typeof f<A, B>` (007 FR-001): the type of a generic function with its type arguments in place.

use rtc_swc::ast::TsTypeParamInstantiation;
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Signature, Type, TypeId};

impl Checker {
    /// `ty`, the type of a value, with the type arguments `written`: its signatures that take that many, or TS2635 when
    /// it has none.
    pub(crate) fn instantiated_query(&mut self, ty: TypeId, written: &TsTypeParamInstantiation) -> TypeId {
        let given: Vec<TypeId> = written.params.iter().map(|arg| self.resolve(arg)).collect();
        let expanded = self.types.expand(ty);
        // The arguments of a class are those of what it makes, which `InstanceType` does not follow.
        let Type::Object { properties, calls } = self.types.get(expanded).clone() else { return ty };
        let fitting: Vec<Signature> =
            calls.into_iter().filter(|call| self.takes_arguments(call, given.len())).collect();
        if fitting.is_empty() {
            let shown = self.types.display(ty);
            let message = format!("Type '{shown}' has no signatures for which the type argument list is applicable.");
            let at = Span {
                lo: written.params.first().map_or(written.span.lo, |arg| arg.span().lo),
                hi: written.params.last().map_or(written.span.hi, |arg| arg.span().hi),
            };
            self.report_official(2635, at, message);
            return self.types.object(properties, Vec::new());
        }
        let spans: Vec<Span> = written.params.iter().map(Spanned::span).collect();
        let around = std::mem::replace(&mut self.call_type_arg_spans, spans);
        let calls = fitting.iter().map(|call| self.instantiate_call(call, &given, &[], None)).collect();
        self.call_type_arg_spans = around;
        self.types.object(properties, calls)
    }

    /// Whether `call` is generic and takes `count` type arguments: those without a default are needed.
    fn takes_arguments(&self, call: &Signature, count: usize) -> bool {
        let is_needed = |param: &&u32| self.types.type_default(**param).is_none();
        let needed = call.type_params.iter().take_while(is_needed).count();
        !call.type_params.is_empty() && (needed..=call.type_params.len()).contains(&count)
    }
}
