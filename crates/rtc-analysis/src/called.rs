//! The type arguments of a generic method called through a type whose method is not generic: an interface with
//! `has(value: string): boolean` admits an object of a class with `has<S>(value: S): boolean`. The call gives none, so
//! each type parameter takes the type of the parameter that the type of the call has where the method has one of its
//! type, and `unknown` when it has none. Those of the implementation of overloads come from the overload that the call
//! chooses.

use rtc_swc::ast::{Expr, Pat, TsEntityName, TsType, TsTypeAnn};
use rtc_swc::common::{BytePos, Span};
use rtc_types::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};

use crate::matching::matched;
use crate::model::{ClassId, FunctionId, Model, Param};
use crate::mono::given;
use crate::subst::{Env, apply, open, parameters};

/// The signature that the call at `span` of `callee`, both of `file`, goes through in code where the type arguments of
/// `env` are in force, with its own type arguments; none when it is not known.
pub fn chosen(
    model: &Model<'_>,
    types: &mut Interner,
    (file, callee, span): (usize, &Expr, Span),
    env: &Env,
) -> Option<Signature> {
    let ty = model.program.type_of(file, callee)?;
    let ty = apply(types, ty, env);
    let members: Vec<TypeId> = types.members(ty).into_iter().map(|member| open(types, member)).collect();
    let calls = members.into_iter().find_map(|member| match types.get(member) {
        Type::Object { calls, .. } if !calls.is_empty() => Some(calls.clone()),
        _ => None,
    })?;
    let call = if let [only] = calls.as_slice() { only } else { calls.get(model.program.overload_at(file, span)?)? };
    if call.type_params.is_empty() {
        return Some(call.clone());
    }
    let arguments = given(model, types, (file, span), env);
    let map: Vec<(u32, TypeId)> = call.type_params.iter().copied().zip(arguments.iter().copied()).collect();
    let call = Signature { type_params: Vec::new(), ..call.clone() };
    (map.len() == arguments.len() && !map.is_empty()).then(|| {
        let call = types.substitute_signature(&call, &map);
        types.worked_out_signature(call)
    })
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

/// The signature of the implementation of overloads `function` with the types that `env` gives to type parameters that
/// are not its own; none for any other function.
pub fn implementing(model: &Model<'_>, types: &mut Interner, function: FunctionId, env: &Env) -> Option<Signature> {
    let own = open(types, implementation(model, function)?);
    let Type::Object { calls, .. } = types.get(own) else { return None };
    let own = calls.first()?.clone();
    let names = &model.functions[function].type_params;
    let around: Env = env.iter().filter(|(name, _)| !names.contains(name)).cloned().collect();
    Some(applied(types, &own, &around))
}

/// `signature` with the type parameters of `env` replaced.
pub fn applied(types: &mut Interner, signature: &Signature, env: &Env) -> Signature {
    let params = signature.params.iter();
    let params = params.map(|param| Parameter { ty: apply(types, param.ty, env), ..param.clone() }).collect();
    let this = signature.this.map(|ty| apply(types, ty, env));
    Signature { params, ret: apply(types, signature.ret, env), this, ..signature.clone() }
}

/// The type arguments of `function`, in code inside `env`, in a call that gives it `arguments` through the signature
/// `called`. Those of the implementation of overloads are what makes its signature that one.
pub fn function_arguments(
    model: &Model<'_>,
    types: &mut Interner,
    (function, env): (FunctionId, &Env),
    (arguments, called): (&[TypeId], Option<&Signature>),
) -> Vec<TypeId> {
    let Some(own) = implementing(model, types, function, env) else { return arguments.to_vec() };
    standing(types, &own, (arguments, called))
}

/// The types for the type parameters of `generic`: those that make it `known`, or `arguments` when they are as many, or
/// what stands for each one.
pub fn standing(
    types: &mut Interner,
    generic: &Signature,
    (arguments, known): (&[TypeId], Option<&Signature>),
) -> Vec<TypeId> {
    let given = Some(arguments).filter(|arguments| arguments.len() == generic.type_params.len());
    let found = known.map(|known| matched(types, &generic.type_params, generic, known));
    let stand = erased(types, &generic.type_params);
    let stands = |(at, (_, stand)): (usize, &(u32, TypeId))| {
        let found = found.as_ref().and_then(|found| found[at]);
        found.or_else(|| given.map(|given| given[at])).unwrap_or(*stand)
    };
    stand.iter().enumerate().map(stands).collect()
}

/// The type arguments of the method `function` of a class with the type arguments `env`, in a call that gives it
/// `arguments` through the signature `called`.
pub fn method_arguments(
    model: &Model<'_>,
    types: &mut Interner,
    (function, env): (FunctionId, &Env),
    (arguments, called): (&[TypeId], Option<&Signature>),
) -> Vec<TypeId> {
    let info = &model.functions[function];
    if implementation(model, function).is_some() {
        return function_arguments(model, types, (function, env), (arguments, called));
    }
    if arguments.len() == info.type_params.len() {
        return arguments.to_vec();
    }
    let given = |name: &String| {
        let position = info.params.iter().position(|param| is_of(param, name))?;
        Some(called?.params.get(position)?.ty)
    };
    let given: Vec<Option<TypeId>> = info.type_params.iter().map(given).collect();
    given.into_iter().map(|ty| ty.map_or(well_known::UNKNOWN, |ty| open(types, ty))).collect()
}

/// Whether the constraints of the type parameters of the method `name`, of the class `class` with the type arguments
/// `env`, have no place for `arguments`: a call of it on another object gave them. A `set<K extends keyof T>` takes the
/// keys of its own `T` alone.
pub fn is_of_another(
    model: &Model<'_>,
    types: &mut Interner,
    (class, name, env): (ClassId, &str, &Env),
    arguments: &[TypeId],
) -> bool {
    let instance = open(types, model.program.classes[class].instance);
    let Type::Object { properties, .. } = types.get(instance) else { return false };
    let Some(method) = properties.iter().find(|property| property.name == name).map(|property| property.ty) else {
        return false;
    };
    let method = open(types, method);
    let params = match types.get(method) {
        Type::Object { calls, .. } if calls.len() == 1 => calls[0].type_params.clone(),
        _ => return false,
    };
    params.iter().zip(arguments).any(|(param, argument)| {
        let Some(constraint) = types.constraint(*param) else { return false };
        let constraint = apply(types, constraint, env);
        let constraint = open(types, constraint);
        let keys = types.members(constraint);
        let is_literal = |ty: &TypeId| matches!(types.get(*ty), Type::StringLiteral(_) | Type::NumberLiteral(_));
        let is_known = constraint == well_known::NEVER || keys.iter().all(is_literal);
        is_known && types.members(*argument).iter().any(|given| is_literal(given) && !keys.contains(given))
    })
}

/// The names of the type parameters in the constraints of those of the methods of `class`: `T` when it has a
/// `set<K extends keyof T>`. [`is_of_another`] asks what they are.
pub fn key_owners(model: &Model<'_>, class: ClassId) -> Vec<String> {
    let types = &model.program.types;
    let mut out = Vec::new();
    for property in types.declared_properties(model.program.classes[class].instance) {
        let Type::Object { calls, .. } = types.get(property.ty) else { continue };
        for param in calls.iter().flat_map(|call| &call.type_params) {
            let owners = types.constraint(*param).map(|constraint| parameters(types, constraint));
            out.extend(owners.unwrap_or_default().into_iter().map(|(_, name)| name));
        }
    }
    out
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
