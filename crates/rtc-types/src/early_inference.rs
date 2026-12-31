//! What an object literal with functions that take their types from the context tells of the type parameters of a call
//! before those functions are read, as in the official compiler: `define({ args: { name: … }, run: ({ args }) =>
//! … })` infers from `args` first, and `run` is read with what that gave.

use rtc_swc::ast::{Expr, ObjectLit, Prop, PropOrSpread};

use crate::binder::Checker;
use crate::intern::{Signature, TypeId, well_known};
use crate::overloads::needs_context;

impl Checker {
    /// The type of `argument`, the one at `index` of a call of `signature`, without the functions that need a context; the
    /// error type, which tells nothing, for one that is no object literal. What is wrong in it is said when it is
    /// checked whole.
    pub(crate) fn early_argument(&mut self, signature: &Signature, index: usize, argument: &Expr) -> TypeId {
        let Expr::Object(object) = crate::flow::unparenthesized(argument) else { return well_known::ERROR };
        let known = Expr::Object(without_functions(object));
        let param = signature.params.get(index).filter(|param| !param.rest).map(|param| param.ty);
        let context = param.and_then(|ty| self.open_context(ty, &signature.type_params));
        let reported = self.diagnostics.len();
        let ty = self.in_open_lists(&known, (param, &signature.type_params), |checker| match param {
            Some(param) => checker.check_const_parts(&known, param, context),
            None => checker.check_expr(&known, context),
        });
        self.diagnostics.truncate(reported);
        ty
    }
}

/// `object` without the properties whose value is a function that needs a context, inside the objects it holds too.
fn without_functions(object: &ObjectLit) -> ObjectLit {
    let kept = object.props.iter().filter_map(|prop| {
        let PropOrSpread::Prop(written) = prop else { return Some(prop.clone()) };
        let Prop::KeyValue(pair) = written.as_ref() else {
            let alone = ObjectLit { span: object.span, props: vec![prop.clone()] };
            return (!needs_context(&Expr::Object(alone))).then(|| prop.clone());
        };
        if !needs_context(&pair.value) {
            return Some(prop.clone());
        }
        let Expr::Object(inner) = crate::flow::unparenthesized(&pair.value) else { return None };
        let mut pair = pair.clone();
        pair.value = Box::new(Expr::Object(without_functions(inner)));
        Some(PropOrSpread::Prop(Box::new(Prop::KeyValue(pair))))
    });
    ObjectLit { span: object.span, props: kept.collect() }
}
