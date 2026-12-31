//! The place that a stack gives to an expression, which is the one that V8 gives (`contracts/stack-format.md`).

use rtc_swc::ast::{Callee, Expr, MemberExpr, MemberProp, OptChainBase, SuperProp, TsTypeParamInstantiation};
use rtc_swc::common::{BytePos, Span, Spanned};

/// The two characters of the `?.` before the arguments of a call.
const OPTIONAL: u32 = 2;

/// The start of the name that `member` writes after a dot. One in brackets, which the checker leaves as a name too, is
/// not the end of the member: its `]` is.
fn name_in(member: &MemberExpr) -> Option<BytePos> {
    let MemberProp::Ident(name) = &member.prop else { return None };
    (name.span.hi == member.span.hi).then_some(name.span.lo)
}

/// The start of the name that `expr` ends in: that of `b` in `a.b`.
fn name_of(expr: &Expr) -> Option<BytePos> {
    match expr {
        Expr::Ident(name) => Some(name.span.lo),
        Expr::Member(member) => name_in(member),
        Expr::SuperProp(member) => match &member.prop {
            SuperProp::Ident(name) => Some(name.span.lo),
            SuperProp::Computed(_) => None,
        },
        Expr::OptChain(chain) => match &*chain.base {
            OptChainBase::Member(member) => name_in(member),
            OptChainBase::Call(_) => None,
        },
        Expr::TsNonNull(inner) => name_of(&inner.expr),
        _ => None,
    }
}

/// The place of a call of `callee`: its name, or the arguments when it does not end in one.
fn called(callee: &Expr, types: Option<&TsTypeParamInstantiation>) -> BytePos {
    let end = types.map_or_else(|| callee.span().hi, |types| types.span.hi);
    name_of(callee).unwrap_or(end)
}

fn start(expr: &Expr) -> BytePos {
    match expr {
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => called(callee, call.type_args.as_deref()),
            Callee::Super(_) | Callee::Import(_) => call.span.lo,
        },
        Expr::Member(member) => name_of(expr).unwrap_or(match &member.prop {
            MemberProp::PrivateName(name) => name.span.lo,
            _ => member.obj.span().hi,
        }),
        Expr::SuperProp(member) => name_of(expr).unwrap_or(member.span.lo),
        Expr::TaggedTpl(tagged) => tagged.tpl.span.lo,
        Expr::OptChain(chain) => match &*chain.base {
            OptChainBase::Member(member) => name_of(expr).unwrap_or(member.obj.span().hi),
            OptChainBase::Call(call) if chain.optional => {
                let types = call.type_args.as_ref().map(|types| types.span.hi);
                types.unwrap_or(BytePos(call.callee.span().hi.0 + OPTIONAL))
            }
            OptChainBase::Call(call) => called(&call.callee, call.type_args.as_deref()),
        },
        _ => expr.span().lo,
    }
}

/// The place of `expr` in a stack. What the compiler writes has none of its own.
pub(crate) fn place_in_stack(expr: &Expr) -> Span {
    let (whole, lo) = (expr.span(), start(expr));
    if (whole.lo..=whole.hi).contains(&lo) { Span { lo, ..whole } } else { whole }
}
