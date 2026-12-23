//! A call or a `new` whose type arguments are too few or too many for its signature (TS2558). As in the official
//! compiler, that is its only error: its arguments are read with the types that the parameters would have, and it gives
//! what the signature returns.

use rtc_swc::ast::{ExprOrSpread, TsTypeParamInstantiation};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Signature, TypeId};

/// Where the type arguments of a call are written: from the first one to the last one.
pub(crate) fn written_at(written: Option<&TsTypeParamInstantiation>) -> Option<Span> {
    let params = &written?.params;
    Some(Span { lo: params.first()?.span().lo, hi: params.last()?.span().hi })
}

impl Checker {
    /// The result of a call of `signature` with the type arguments `given`, which are not as many as it takes.
    pub(crate) fn miscounted_call(&mut self, signature: &Signature, given: &[TypeId], args: &[ExprOrSpread]) -> TypeId {
        let count = given.len().min(signature.type_params.len());
        let reported = self.diagnostics.len();
        let signature =
            if count == 0 { signature.clone() } else { self.instantiate_call(signature, &given[..count], &[], None) };
        self.last_type_arguments.clear();
        self.call_type_arg_spans.clear();
        // The constraints of the type parameters are not looked at.
        self.diagnostics.truncate(reported);
        for (i, arg) in args.iter().enumerate() {
            let context = if arg.spread.is_some() { None } else { self.overload_parameter(&signature, i) };
            self.check_expr(&arg.expr, context);
        }
        signature.ret
    }
}
