//! `Object.assign({ … }, first, second)`: the object with the properties of the literal and then those of each one, which
//! is what a spread of them makes. Onto an object that already exists there is none: `strict::object-assign`.

use rtc_swc::ast::{CallExpr, Callee, Expr, MemberProp, ObjectLit, PropOrSpread, SpreadElement};
use rtc_swc::common::Spanned;

use crate::strict_rules::strip;

/// The function of `Object` that copies the properties of objects to another.
pub(crate) const ASSIGN: &str = "assign";

/// The literal that makes what `call` gives, when it copies onto an object literal; `is_object` says whether an
/// expression is the global `Object`.
pub(crate) fn literal(call: &CallExpr, is_object: impl Fn(&Expr) -> bool) -> Option<ObjectLit> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let Expr::Member(member) = strip(callee) else { return None };
    let MemberProp::Ident(name) = &member.prop else { return None };
    if &*name.sym != ASSIGN || !is_object(&member.obj) || call.args.iter().any(|arg| arg.spread.is_some()) {
        return None;
    }
    let (onto, sources) = call.args.split_first()?;
    let Expr::Object(onto) = strip(&onto.expr) else { return None };
    let copied = sources.iter().map(|source| {
        PropOrSpread::Spread(SpreadElement { dot3_token: source.expr.span(), expr: source.expr.clone() })
    });
    Some(ObjectLit { span: call.span, props: onto.props.iter().cloned().chain(copied).collect() })
}
