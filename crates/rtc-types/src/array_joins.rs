//! `lists.concat(list)` where `list` is an element of `lists` (003): the call adds the elements of `list`, which are no
//! elements of `lists`, and the library types take it all the same.

use rtc_swc::ast::{CallExpr, Expr, ExprOrSpread, MemberProp};

use crate::intern::{Interner, Type, TypeId};
use crate::relate::Relations;
use crate::strict_rules::{Rules, strip};

/// Reports each argument of a call of the `concat` of an array whose elements the array does not take.
pub(crate) fn concat_rule(rules: &mut Rules<'_>, call: &CallExpr, callee: &Expr) {
    let Expr::Member(member) = callee else { return };
    if !matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == "concat") {
        return;
    }
    let Some(receiver) = rules.type_of(&member.obj) else { return };
    let args = call.args.iter().flat_map(written);
    let given: Vec<_> = args.filter_map(|arg| Some((arg, rules.type_of(&arg.expr)?))).collect();
    let types = rules.scratch.get_or_insert_with(|| rules.program.types.clone());
    let arrays: Vec<TypeId> = types.members(receiver).into_iter().filter_map(|ty| elements(types, ty)).collect();
    let mut found = Vec::new();
    for (arg, ty) in given {
        let parts = if arg.spread.is_some() { elements(types, ty).into_iter().collect() } else { vec![ty] };
        let is_lost = |part: &TypeId| arrays.iter().any(|element| adds_others(types, *part, *element));
        if parts.iter().any(is_lost) {
            found.push(strip(&arg.expr));
        }
    }
    for arg in found {
        let span = rtc_swc::common::Spanned::span(arg);
        let label = format!("the elements of '{}', and not the array", rules.source(span));
        let message = "'concat' adds the elements of an array, and these are not elements of the other".to_owned();
        rules.emit_at("strict::concat-elements", span, message, label);
    }
}

/// The arguments that `arg` writes: the elements of an array literal that it spreads.
fn written(arg: &ExprOrSpread) -> Vec<&ExprOrSpread> {
    match strip(&arg.expr) {
        Expr::Array(array) if arg.spread.is_some() => array.elems.iter().flatten().flat_map(written).collect(),
        _ => vec![arg],
    }
}

/// The type of the elements of `ty`, when it is an array or a tuple.
fn elements(types: &mut Interner, ty: TypeId) -> Option<TypeId> {
    let ty = types.expand(ty);
    match types.get(ty).clone() {
        Type::Array { element, .. } => Some(element),
        Type::Tuple { elements, .. } => Some(types.union(&elements)),
        _ => None,
    }
}

/// Whether a value of type `given` goes in an array of `element` as an element, and is an array of something else.
fn adds_others(types: &mut Interner, given: TypeId, element: TypeId) -> bool {
    types.members(given).into_iter().any(|member| {
        let mut relations = Relations::default();
        if !relations.assignable(types, member, element) {
            return false;
        }
        if let Some(inner) = elements(types, member) {
            return !relations.assignable(types, inner, element);
        }
        // A type parameter may stand for an array.
        let Type::Param(param) = types.get(member) else { return false };
        types.constraint(*param).is_none_or(|bound| may_be_array(types, bound))
    })
}

/// Whether an array is a value of the type `bound`.
fn may_be_array(types: &mut Interner, bound: TypeId) -> bool {
    types.members(bound).into_iter().any(|member| {
        let member = types.expand(member);
        match types.get(member) {
            Type::Unknown
            | Type::Error
            | Type::NonPrimitive
            | Type::Array { .. }
            | Type::Tuple { .. }
            | Type::Object { .. } => true,
            Type::Param(param) => types.constraint(*param).is_none_or(|bound| may_be_array(types, bound)),
            _ => false,
        }
    })
}
