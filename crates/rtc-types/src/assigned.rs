//! `Object.assign({ … }, first, second)`: the object with the properties of the literal and then those of each one, which
//! is what a spread of them makes. Onto an object that already exists there is none: `strict::object-assign`.

use std::collections::BTreeMap;

use rtc_swc::ast::{CallExpr, Callee, Expr, MemberProp, ObjectLit, PropOrSpread, SpreadElement};
use rtc_swc::common::Spanned;

use crate::intern::{Interner, TypeId, is_signature_key, well_known};
use crate::relate::Relations;
use crate::strict_rules::{Rules, strip};

/// The function of `Object` that copies the properties of objects to another.
pub(crate) const ASSIGN: &str = "assign";

/// A property that one of the objects gives: the types that its value may have, and whether it is always there.
struct Given {
    types: Vec<TypeId>,
    is_sure: bool,
}

/// The properties of a value of type `ty`. One that may be `undefined` or `null` gives none then.
fn given(types: &mut Interner, ty: TypeId) -> BTreeMap<String, Given> {
    let members = types.members(ty);
    let mut out: BTreeMap<String, Given> = BTreeMap::new();
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    for member in &members {
        for property in types.object_properties(*member).unwrap_or_default() {
            if is_signature_key(&property.name) {
                continue;
            }
            let is_sure = !property.optional;
            *places.entry(property.name.clone()).or_default() += usize::from(is_sure);
            out.entry(property.name)
                .or_insert_with(|| Given { types: Vec::new(), is_sure: false })
                .types
                .push(property.ty);
        }
    }
    for (name, given) in &mut out {
        given.is_sure = places.get(name) == Some(&members.len());
    }
    out
}

/// The type of the property `name` of what the call gives, when it is known.
fn held(types: &mut Interner, whole: TypeId, name: &str) -> Option<TypeId> {
    let property = types.object_properties(whole)?.into_iter().find(|property| property.name == name)?;
    (property.ty != well_known::ERROR).then_some(property.ty)
}

/// Whether a property of an object of type `onto` has a value that the one of `whole` has no room for.
pub(crate) fn is_apart(types: &mut Interner, onto: TypeId, whole: TypeId) -> bool {
    let mut relations = Relations::default();
    given(types, onto).into_iter().any(|(name, given)| {
        let Some(held) = held(types, whole, &name) else { return false };
        given.types.into_iter().any(|ty| !relations.would_fit(types, ty, held))
    })
}

/// Reports the object of `call` that gives a property a value of a type that the result does not say. TypeScript gives
/// the result the types of all of them at once, so a number and then a text are a `never`, and the value is the text.
pub(crate) fn rule(rules: &mut Rules<'_>, call: &CallExpr) {
    let Some(whole) = rules.type_of(&Expr::Call(call.clone())) else { return };
    let objects: Option<Vec<TypeId>> = call.args.iter().map(|arg| rules.type_of(&arg.expr)).collect();
    let Some(objects) = objects else { return };
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let mut relations = Relations::default();
    let mut later: Vec<String> = Vec::new();
    let mut found = None;
    for (arg, object) in call.args.iter().zip(objects).rev() {
        for (name, given) in given(types, object) {
            if later.contains(&name) {
                continue;
            }
            let held = held(types, whole, &name);
            let other = held.and_then(|held| {
                given.types.iter().copied().find(|ty| !relations.would_fit(types, *ty, held)).map(|ty| (ty, held))
            });
            if let Some((ty, held)) = other {
                found = Some((arg.expr.span(), name.clone(), types.display(ty), types.display(held)));
            }
            if given.is_sure {
                later.push(name);
            }
        }
    }
    if let Some((at, name, ty, held)) = found {
        let message =
            format!("the type of this 'Object.assign' says '{held}' for '{name}', whose value may be a '{ty}'");
        rules.emit_at("strict::object-assign", at, message, format!("gives '{name}'"));
    }
}

/// The object literal that `call` copies onto, when it is an `Object.assign` of objects; `is_object` says whether an
/// expression is the global `Object`.
pub(crate) fn onto(call: &CallExpr, is_object: impl Fn(&Expr) -> bool) -> Option<&Expr> {
    let Callee::Expr(callee) = &call.callee else { return None };
    let Expr::Member(member) = strip(callee) else { return None };
    let MemberProp::Ident(name) = &member.prop else { return None };
    if &*name.sym != ASSIGN || !is_object(&member.obj) || call.args.iter().any(|arg| arg.spread.is_some()) {
        return None;
    }
    call.args.first().map(|onto| strip(&onto.expr)).filter(|onto| matches!(onto, Expr::Object(_)))
}

/// The literal that makes what `call` gives, which copies onto the literal `onto`. When that one `is_apart`, another
/// object takes the place of a value that the result has no room for, so it is an object of its own.
pub(crate) fn literal(call: &CallExpr, onto: &Expr, is_apart: bool) -> ObjectLit {
    let copy = |object: &Expr| {
        PropOrSpread::Spread(SpreadElement { dot3_token: object.span(), expr: Box::new(object.clone()) })
    };
    let own = match onto {
        Expr::Object(literal) if !is_apart => literal.props.clone(),
        _ => vec![copy(onto)],
    };
    let copied = call.args.iter().skip(1).map(|source| copy(&source.expr));
    ObjectLit { span: call.span, props: own.into_iter().chain(copied).collect() }
}
