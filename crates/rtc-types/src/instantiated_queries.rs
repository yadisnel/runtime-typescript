//! `f<A, B>` and `typeof f<A, B>`: a generic function or class with its type arguments in place, as a value and as a type.

use rtc_swc::ast::{Expr, TsInstantiation, TsTypeParamInstantiation};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Signature, Type, TypeId, is_construct_key, well_known};

impl Checker {
    /// `ty`, the type of a value, with the type arguments `written`: its signatures that take that many, or TS2635 when
    /// it has none. A class has them in what makes its objects.
    pub(crate) fn instantiated_query(&mut self, ty: TypeId, written: &TsTypeParamInstantiation) -> TypeId {
        let given: Vec<TypeId> = written.params.iter().map(|arg| self.resolve(arg)).collect();
        let expanded = match *self.types.get(ty) {
            Type::Class(class) => self.types.class_shape(class).unwrap_or(ty),
            _ => self.apparent_callee(ty),
        };
        let Type::Object { mut properties, calls } = self.types.get(expanded).clone() else { return ty };
        let spans: Vec<Span> = written.params.iter().map(Spanned::span).collect();
        let around = std::mem::replace(&mut self.call_type_arg_spans, spans);
        let calls = self.with_type_arguments(calls, &given);
        let mut is_applicable = !calls.is_empty();
        let mut params = Vec::new();
        for made in properties.iter_mut().filter(|property| is_construct_key(&property.name)) {
            let Type::Object { properties: own, calls } = self.types.get(made.ty).clone() else { continue };
            params
                .extend(calls.iter().flat_map(|call| call.type_params.iter().map(|param| (*param, well_known::ERROR))));
            let calls = self.with_type_arguments(calls, &given);
            is_applicable |= !calls.is_empty();
            made.ty = self.types.object(own, calls);
        }
        // The prototype is of any of its objects.
        if let Some(prototype) = properties.iter_mut().find(|property| property.name == "prototype") {
            prototype.ty = self.types.substitute(prototype.ty, &params);
        }
        self.call_type_arg_spans = around;
        if !is_applicable {
            self.report_inapplicable(ty, written);
            properties.retain(|property| !is_construct_key(&property.name));
        }
        self.types.object(properties, calls)
    }

    /// Those of `calls` that take as many type arguments as `given`, with them in place.
    fn with_type_arguments(&mut self, calls: Vec<Signature>, given: &[TypeId]) -> Vec<Signature> {
        let fitting: Vec<Signature> =
            calls.into_iter().filter(|call| self.takes_arguments(call, given.len())).collect();
        fitting.iter().map(|call| self.instantiate_call(call, given, &[], None)).collect()
    }

    fn report_inapplicable(&mut self, ty: TypeId, written: &TsTypeParamInstantiation) {
        let shown = self.types.display(ty);
        let message = format!("Type '{shown}' has no signatures for which the type argument list is applicable.");
        let at = Span {
            lo: written.params.first().map_or(written.span.lo, |arg| arg.span().lo),
            hi: written.params.last().map_or(written.span.hi, |arg| arg.span().hi),
        };
        self.report_official(2635, at, message);
    }

    /// Whether `call` is generic and takes `count` type arguments: those without a default are needed.
    fn takes_arguments(&self, call: &Signature, count: usize) -> bool {
        let is_needed = |param: &&u32| self.types.type_default(**param).is_none();
        let needed = call.type_params.iter().take_while(is_needed).count();
        !call.type_params.is_empty() && (needed..=call.type_params.len()).contains(&count)
    }

    /// The type of `f<A, B>`. Its type arguments are recorded where the function is named, which is the place of the
    /// value that is made for them, and for the whole expression.
    pub(crate) fn instantiated_value(&mut self, value: &TsInstantiation) -> TypeId {
        self.check_type_arguments(Some(&value.type_args));
        let ty = self.check_expr(&value.expr, None);
        if value.type_args.params.is_empty() {
            return ty;
        }
        self.last_type_arguments.clear();
        let instantiated = self.instantiated_query(ty, &value.type_args);
        if !self.last_type_arguments.is_empty() {
            let written: Vec<Span> = value.type_args.params.iter().map(Spanned::span).collect();
            let named = crate::flow::unparenthesized(&value.expr).span();
            self.record_type_arguments_at(named, &written);
            self.last_type_arguments.clear();
            self.copy_type_arguments(named, value.span);
        }
        instantiated
    }

    fn copy_type_arguments(&mut self, from: Span, to: Span) {
        if let Some(given) = self.ir.type_arguments_of(self.file, from).cloned() {
            self.ir.type_arguments(self.file, to, given);
        }
    }

    /// Gives the call, the `new` or the tag at `span` the type arguments of its callee when they are written in it:
    /// `(f<A>)(value)` calls the same function as `f<A>(value)`. It goes after the check of the call, which records none.
    pub(crate) fn record_instantiated_callee(&mut self, callee: &Expr, span: Span) {
        if let Expr::TsInstantiation(value) = crate::flow::unparenthesized(callee) {
            self.copy_type_arguments(value.span, span);
        }
    }
}
