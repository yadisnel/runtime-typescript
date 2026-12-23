//! What the names of a type stand for where it is read (007 T013, FR-001): the types given to the parameters of a
//! generic alias, with the place each was written in, and the parts of the tree that say what a type names.

use std::sync::Arc;

use rtc_swc::ast::{
    Expr, Lit, TsEntityName, TsLit, TsType, TsTypeAliasDecl, TsTypeElement, TsTypeRef, TsUnionOrIntersectionType,
};
use rtc_swc::common::{Span, Spanned};

/// What a type parameter stands for where a type is read.
#[derive(Clone)]
pub(crate) enum Bound<'a> {
    /// Nothing known: the declaration itself is being resolved.
    Open,
    /// A type written elsewhere.
    Is(&'a TsType, Env<'a>),
    /// One key of a mapped type.
    Key(String),
}

pub(crate) type Env<'a> = Arc<Vec<(&'a str, Bound<'a>)>>;

fn same_bound(a: &Bound<'_>, b: &Bound<'_>) -> bool {
    match (a, b) {
        (Bound::Open, Bound::Open) => true,
        (Bound::Key(a), Bound::Key(b)) => a == b,
        (Bound::Is(a, within_a), Bound::Is(b, within_b)) => a.span() == b.span() && same_env(within_a, within_b),
        _ => false,
    }
}

pub(crate) fn same_env(a: &Env<'_>, b: &Env<'_>) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| a.0 == b.0 && same_bound(&a.1, &b.1))
}

pub(crate) fn lookup<'e, 'a>(env: &'e Env<'a>, name: &str) -> Option<&'e Bound<'a>> {
    env.iter().rev().find(|(own, _)| *own == name).map(|(_, bound)| bound)
}

/// The name of a type reference that is no path.
pub(crate) fn plain_name(reference: &TsTypeRef) -> Option<&str> {
    match &reference.type_name {
        TsEntityName::Ident(name) => Some(&name.sym),
        TsEntityName::TsQualifiedName(_) => None,
    }
}

pub(crate) fn arguments(reference: &TsTypeRef) -> &[Box<TsType>] {
    reference.type_params.as_ref().map_or(&[], |args| args.params.as_slice())
}

pub(crate) fn joined(ty: &TsUnionOrIntersectionType) -> &[Box<TsType>] {
    match ty {
        TsUnionOrIntersectionType::TsUnionType(union) => &union.types,
        TsUnionOrIntersectionType::TsIntersectionType(intersection) => &intersection.types,
    }
}

/// What the parameters of a generic alias stand for in `reference`.
pub(crate) fn bind<'a>(alias: &'a TsTypeAliasDecl, reference: &'a TsTypeRef, env: &Env<'a>) -> Option<Env<'a>> {
    let given = arguments(reference);
    let mut bound: Vec<(&'a str, Bound<'a>)> = Vec::new();
    for (i, param) in alias.type_params.iter().flat_map(|list| &list.params).enumerate() {
        let value = match (given.get(i), &param.default) {
            (Some(arg), _) => closure(arg, env),
            (None, Some(default)) => Bound::Is(default, Arc::new(bound.clone())),
            (None, None) => Bound::Open,
        };
        bound.push((&param.name.sym, value));
    }
    (!bound.is_empty()).then(|| Arc::new(bound))
}

/// What a type argument stands for: the type it names, when it is a parameter of the place it is written in.
fn closure<'a>(arg: &'a TsType, env: &Env<'a>) -> Bound<'a> {
    if let TsType::TsTypeRef(reference) = arg
        && arguments(reference).is_empty()
        && let Some(bound) = plain_name(reference).and_then(|name| lookup(env, name))
    {
        return bound.clone();
    }
    Bound::Is(arg, Arc::clone(env))
}

/// The key of a property signature with a type, that type and the place of the key.
pub(crate) fn annotated_property(member: &TsTypeElement) -> Option<(String, &TsType, Span)> {
    let TsTypeElement::TsPropertySignature(property) = member else { return None };
    let key = match property.key.as_ref() {
        Expr::Ident(key) if !property.computed => key.sym.to_string(),
        Expr::Lit(Lit::Str(key)) => key.value.to_string_lossy().into_owned(),
        Expr::Lit(Lit::Num(key)) => key.value.to_string(),
        _ => return None,
    };
    Some((key, property.type_ann.as_deref()?.type_ann.as_ref(), property.key.span()))
}

/// The names an index type may have, when they are written.
pub(crate) fn index_names(index: &TsType, env: &Env<'_>) -> Vec<String> {
    match index {
        TsType::TsParenthesizedType(inner) => index_names(&inner.type_ann, env),
        TsType::TsLitType(literal) => match &literal.lit {
            TsLit::Str(text) => vec![text.value.to_string_lossy().into_owned()],
            TsLit::Number(number) => vec![number.value.to_string()],
            _ => Vec::new(),
        },
        TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(union)) => {
            union.types.iter().flat_map(|member| index_names(member, env)).collect()
        }
        TsType::TsTypeRef(reference) => match plain_name(reference).and_then(|name| lookup(env, name)) {
            Some(Bound::Is(ty, within)) => index_names(ty, within),
            Some(Bound::Key(name)) => vec![name.clone()],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}
