//! The type arguments of a generic method called through a type whose method is not generic: an interface with
//! `has(value: string): boolean` admits an object of a class with `has<S>(value: S): boolean`. The call gives none, so
//! each type parameter takes the type of the parameter that the type of the call has where the method has one of its
//! type, and `unknown` when it has none.

use rtc_swc::ast::{Expr, Pat, TsEntityName, TsType, TsTypeAnn};
use rtc_swc::common::{BytePos, Span};
use rtc_types::intern::{Interner, Type, TypeId, well_known};

use crate::model::{FunctionId, Model, Param};
use crate::subst::{Env, apply, open, parameters};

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

/// The type of `function` by itself, when it implements the signatures of other declarations.
#[must_use]
pub fn implementation(model: &Model<'_>, function: FunctionId) -> Option<TypeId> {
    let node = model.functions[function].node;
    model.program.implementation_at(node.file, Span { lo: BytePos(node.lo), hi: BytePos(node.hi) })
}

/// What stands for each of the type parameters `params` where nothing gives them: their constraint, or `unknown`.
pub fn erased(types: &mut Interner, params: &[u32]) -> Vec<(u32, TypeId)> {
    let none: Vec<(u32, TypeId)> = params.iter().map(|param| (*param, well_known::UNKNOWN)).collect();
    let constraint = |param: &u32| {
        let ty = types.constraint(*param).map(|ty| types.substitute(ty, &none));
        (*param, ty.map(|ty| open(types, ty)).filter(|ty| *ty != well_known::NEVER).unwrap_or(well_known::UNKNOWN))
    };
    params.iter().map(constraint).collect()
}

/// The type arguments of `function` in a call that gives it `arguments`. The implementation of overloads has those of
/// the overload that the call chooses when it has as many type parameters, and otherwise what stands for each one.
pub fn function_arguments(
    model: &Model<'_>,
    types: &mut Interner,
    function: FunctionId,
    arguments: &[TypeId],
) -> Vec<TypeId> {
    let names = &model.functions[function].type_params;
    let Some(own) = implementation(model, function).filter(|_| arguments.len() != names.len()) else {
        return arguments.to_vec();
    };
    let declared = parameters(types, own);
    let stands = |name: &String| {
        let id = declared.iter().find(|(_, own)| own == name).map(|(id, _)| *id);
        id.and_then(|id| erased(types, &[id]).pop()).map_or(well_known::UNKNOWN, |(_, ty)| ty)
    };
    names.iter().map(stands).collect()
}

/// The type arguments of the method `function` in a call that gives it `arguments` through a type whose parameters
/// have the types `called`.
pub fn method_arguments(
    model: &Model<'_>,
    types: &mut Interner,
    function: FunctionId,
    arguments: &[TypeId],
    called: &[TypeId],
) -> Vec<TypeId> {
    let info = &model.functions[function];
    if arguments.len() == info.type_params.len() {
        return arguments.to_vec();
    }
    if implementation(model, function).is_some() {
        return function_arguments(model, types, function, arguments);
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
