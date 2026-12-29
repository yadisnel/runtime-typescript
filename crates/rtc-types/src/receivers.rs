//! The `this` parameter of a function: the type its receiver must have at each call.
use rtc_swc::ast::{Expr, Function, TsFnParam};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};

impl Checker {
    /// The type the `this` parameter of a function declares, if it has one.
    pub(crate) fn declared_this(&mut self, function: &Function) -> Option<TypeId> {
        let annotation = function.this_param.as_ref()?.type_ann.as_ref()?;
        Some(self.resolve(&annotation.type_ann))
    }

    /// The type of `this` in a function expression that declares none, from the function type expected where it is.
    pub(crate) fn contextual_this(&mut self, function: &Function, contextual: Option<&Signature>) -> Option<TypeId> {
        // The official compiler gives a generic function nothing from its context.
        let this = contextual.filter(|_| function.type_params.is_none())?.this?;
        self.ir.contextual_this.insert((self.file, function.span));
        Some(this)
    }

    /// The type the `this` parameter of a function type declares, with the parameters that are arguments.
    pub(crate) fn split_this<'p>(&mut self, params: &'p [TsFnParam]) -> (Option<TypeId>, &'p [TsFnParam]) {
        let Some((TsFnParam::Ident(first), others)) = params.split_first().filter(|(p, _)| is_this(p)) else {
            return (None, params);
        };
        (first.type_ann.as_ref().map(|annotation| self.resolve(&annotation.type_ann)), others)
    }

    /// The type of a function whose receiver must have the type `this`.
    pub(crate) fn with_receiver(&mut self, function: TypeId, this: Option<TypeId>) -> TypeId {
        let Type::Object { properties, calls } = self.types.get(function).clone() else { return function };
        if this.is_none() {
            return function;
        }
        let calls = calls.into_iter().map(|call| Signature { this, ..call }).collect();
        self.types.intern(Type::Object { properties, calls })
    }

    /// The type of the receiver a call of `callee` gives: `void` for a call of a plain name.
    pub(crate) fn given_receiver(&mut self, callee: &Expr) -> TypeId {
        let object = match crate::flow::without_assertions(callee) {
            Expr::Member(member) => &member.obj,
            Expr::OptChain(chain) => match chain.base.as_ref() {
                rtc_swc::ast::OptChainBase::Member(member) => &member.obj,
                rtc_swc::ast::OptChainBase::Call(_) => return well_known::VOID,
            },
            _ => return well_known::VOID,
        };
        // A chain calls nothing when what is before the `?.` is `null` or `undefined`, which is an error elsewhere.
        let given = self.ir.type_of(self.file, object).unwrap_or(well_known::ERROR);
        self.non_null(given)
    }

    /// TS2684 for a call whose receiver does not have the type the function declares for `this`.
    pub(crate) fn check_receiver(&mut self, signature: &Signature, callee: &Expr, call: Span) {
        let Some(wanted) = signature.this.filter(|ty| *ty != well_known::VOID) else { return };
        let callee = crate::flow::without_assertions(callee);
        if matches!(callee, Expr::SuperProp(_)) {
            return;
        }
        let given = self.given_receiver(callee);
        if self.assignable(given, wanted) {
            return;
        }
        let at = match callee {
            Expr::Member(member) => member.obj.span(),
            _ => call,
        };
        // The official compiler names the properties an object lacks, as in an assignment (TS2741).
        if self.lacks_property(given, wanted) {
            return self.report_not_fitting(given, wanted, at, false);
        }
        let (given, wanted) = (self.types.display(given), self.types.display(wanted));
        let message =
            format!("The 'this' context of type '{given}' is not assignable to method's 'this' of type '{wanted}'.");
        self.report_numbered(codes::NOT_ASSIGNABLE, 2684, at, message);
    }

    /// Whether an object type has not a property another one requires.
    pub(crate) fn lacks_property(&mut self, given: TypeId, wanted: TypeId) -> bool {
        let (given, wanted) = (self.receiver(given), self.receiver(wanted));
        let (Type::Object { properties: has, .. }, Type::Object { properties: asks, .. }) =
            (self.types.get(given), self.types.get(wanted))
        else {
            return false;
        };
        asks.iter().any(|asked| !asked.optional && has.iter().all(|p| p.name != asked.name))
    }
}

fn is_this(param: &TsFnParam) -> bool {
    matches!(param, TsFnParam::Ident(binding) if &*binding.id.sym == "this")
}
