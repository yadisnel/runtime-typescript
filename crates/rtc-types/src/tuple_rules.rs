//! What would give a tuple more or fewer elements than its type says (`strict::tuple-size`): `pair.push(1)`, which the
//! library types take, a write of its `length`, and a write at an index that nothing knows before the program runs. A
//! tuple with optional elements or with a rest has no fixed length, so it takes them.

use rtc_swc::ast::{AssignTarget, Expr, MemberExpr, MemberProp, SimpleAssignTarget};
use rtc_swc::common::Spanned;

use crate::annex_b::name_of;
use crate::intern::{Interner, Type, TypeId};
use crate::lang_kinds::changes_length;
use crate::strict_rules::{Rules, strip};

const TUPLE_SIZE: &str = "strict::tuple-size";

/// Reports a member that changes how many elements an array has, read from a tuple, whether it is called or not.
pub(crate) fn member_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let Some((name, at)) = name_of(member).filter(|(name, _)| changes_length(name)) else { return };
    let Some(tuple) = tuple_of(rules, &member.obj) else { return };
    let message = format!("'{name}' changes how many elements a tuple has");
    let label = format!("the type of '{}' is '{tuple}'", rules.source(member.obj.span()));
    rules.emit_at(TUPLE_SIZE, at, message, label);
}

/// Reports the write of an assignment to one member.
pub(crate) fn assign_rule(rules: &mut Rules<'_>, target: &AssignTarget) {
    match target {
        AssignTarget::Simple(SimpleAssignTarget::Member(member)) => written(rules, member),
        AssignTarget::Simple(SimpleAssignTarget::Paren(inner)) => write_rule(rules, &inner.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsNonNull(inner)) => write_rule(rules, &inner.expr),
        _ => {}
    }
}

/// Reports a write to `target` when it is a member of a tuple whose place is not known.
pub(crate) fn write_rule(rules: &mut Rules<'_>, target: &Expr) {
    if let Expr::Member(member) = strip(target) {
        written(rules, member);
    }
}

fn written(rules: &mut Rules<'_>, member: &MemberExpr) {
    let is_length = name_of(member).is_some_and(|(name, _)| name == "length");
    let is_any_index = matches!(&member.prop, MemberProp::Computed(key)
        if rules.type_of(&key.expr).is_some_and(|ty| is_any_number(&rules.program.types, ty)));
    if !is_length && !is_any_index {
        return;
    }
    let Some(tuple) = tuple_of(rules, &member.obj) else { return };
    let (message, label) = if is_length {
        ("a write of the 'length' of a tuple changes how many elements it has", "'length' of a")
    } else {
        ("a write at an index that is not known may add an element to a tuple", "any index of a")
    };
    rules.emit_at(TUPLE_SIZE, member.span, message.to_owned(), format!("{label} '{tuple}'"));
}

/// Whether `ty` has numbers and does not say which.
fn is_any_number(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).into_iter().any(|member| match types.get(member) {
        Type::Number | Type::Native(_) => true,
        Type::Param(param) => types.constraint(*param).is_some_and(|bound| is_any_number(types, bound)),
        _ => false,
    })
}

/// How the first tuple of a fixed length that the value of `expr` may be is displayed.
fn tuple_of(rules: &mut Rules<'_>, expr: &Expr) -> Option<String> {
    let ty = rules.type_of(expr)?;
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    fixed_tuple(types, ty).map(|tuple| types.display(tuple))
}

fn fixed_tuple(types: &mut Interner, ty: TypeId) -> Option<TypeId> {
    let ty = types.expand(ty);
    types.members(ty).into_iter().find_map(|member| {
        let member = types.expand(member);
        match types.get(member).clone() {
            Type::Tuple { shape, .. } => shape.is_fixed().then_some(member),
            Type::Param(param) => types.constraint(param).and_then(|bound| fixed_tuple(types, bound)),
            Type::Intersection(parts) => parts.into_iter().find_map(|part| fixed_tuple(types, part)),
            _ => None,
        }
    })
}
