//! `new Array(n)`, whose array has `n` holes until `.fill(value)` writes them all (003, JD-007).

use rtc_swc::ast::{Expr, ExprOrSpread, MemberProp, NewExpr};

use crate::intern::{Interner, Type, TypeId};
use crate::strict_rules::strip;

/// The class and the `new` of `new Array(n)` in the call of `callee`, its `fill`, with `args`: only a value, and not
/// the places to write it in.
pub(crate) fn filled<'e>(callee: &'e Expr, args: &[ExprOrSpread]) -> Option<(&'e Expr, &'e NewExpr)> {
    let Expr::Member(member) = strip(callee) else { return None };
    let MemberProp::Ident(name) = &member.prop else { return None };
    let Expr::New(new) = strip(&member.obj) else { return None };
    let is_whole = matches!(args, [value] if value.spread.is_none());
    let is_length = matches!(new.args.as_deref(), Some([length]) if length.spread.is_none());
    (&*name.sym == "fill" && is_whole && is_length).then(|| (strip(&new.callee), new))
}

/// Whether the only argument of `new Array(…)`, of type `ty`, may be a number. A spread argument is it when its
/// iterable may give only one value, a number.
pub(crate) fn may_be_length(types: &mut Interner, ty: TypeId, is_spread: bool) -> bool {
    let ty = types.expand(ty);
    if is_spread {
        return match types.get(ty).clone() {
            Type::Array { element, .. } => may_be_length(types, element, false),
            Type::Tuple { elements, .. } => {
                elements.first().is_some_and(|first| elements.len() == 1 && may_be_length(types, *first, false))
            }
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => false,
            _ => true,
        };
    }
    match types.get(ty).clone() {
        Type::Error | Type::Unknown | Type::Number | Type::NumberLiteral(_) | Type::Native(_) => true,
        Type::Union(members) => members.into_iter().any(|member| may_be_length(types, member, false)),
        Type::EnumMember { value, .. } => may_be_length(types, value, false),
        Type::Param(param) => types.constraint(param).is_none_or(|bound| may_be_length(types, bound, false)),
        _ => false,
    }
}
