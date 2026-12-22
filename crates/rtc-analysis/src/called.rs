//! The type arguments of a generic method called through a type whose method is not generic: an interface with
//! `has(value: string): boolean` admits an object of a class with `has<S>(value: S): boolean`. The call gives none, so
//! each type parameter takes the type of the parameter that the type of the call has where the method has one of its
//! type, and `unknown` when it has none.

use rtc_swc::ast::{Expr, Pat, TsEntityName, TsType, TsTypeAnn};
use rtc_types::intern::{Interner, Type, TypeId, well_known};

use crate::model::{FunctionId, Model, Param};
use crate::subst::{Env, apply, open};

/// The types of the parameters of what `callee`, an expression of `file`, names in code where the type arguments of
/// `env` are in force; none when it is generic or has many signatures.
pub fn called_params(
    model: &Model<'_>,
    types: &mut Interner,
    (file, callee): (usize, &Expr),
    env: &Env,
) -> Vec<TypeId> {
    let Some(ty) = model.program.type_of(file, callee) else { return Vec::new() };
    let ty = apply(types, ty, env);
    let members: Vec<TypeId> = types.members(ty).into_iter().map(|member| open(types, member)).collect();
    let calls = members.into_iter().find_map(|member| match types.get(member) {
        Type::Object { calls, .. } if !calls.is_empty() => Some(calls.clone()),
        _ => None,
    });
    match calls.as_deref() {
        Some([call]) if call.type_params.is_empty() => call.params.iter().map(|p| open(types, p.ty)).collect(),
        _ => Vec::new(),
    }
}

/// The type arguments of the method `function` in a call that gives it `arguments` through a type whose parameters
/// have the types `called`.
#[must_use]
pub fn method_arguments(
    model: &Model<'_>,
    function: FunctionId,
    arguments: &[TypeId],
    called: &[TypeId],
) -> Vec<TypeId> {
    let info = &model.functions[function];
    if arguments.len() == info.type_params.len() {
        return arguments.to_vec();
    }
    let given = |name: &String| {
        let position = info.params.iter().position(|param| is_of(param, name));
        position.and_then(|at| called.get(at)).copied().unwrap_or(well_known::UNKNOWN)
    };
    info.type_params.iter().map(given).collect()
}

/// Whether the type written for `param` is the type parameter `name`.
fn is_of(param: &Param<'_>, name: &str) -> bool {
    let Param::Pattern(pattern) = param else { return false };
    let pattern: &Pat = match pattern {
        Pat::Assign(assign) => &assign.left,
        other => other,
    };
    let annotation: Option<&TsTypeAnn> = match pattern {
        Pat::Ident(ident) => ident.type_ann.as_deref(),
        Pat::Array(array) => array.type_ann.as_deref(),
        Pat::Object(object) => object.type_ann.as_deref(),
        _ => None,
    };
    let Some(TsType::TsTypeRef(reference)) = annotation.map(|annotation| &*annotation.type_ann) else { return false };
    matches!(&reference.type_name, TsEntityName::Ident(ident) if ident.sym == *name)
}
