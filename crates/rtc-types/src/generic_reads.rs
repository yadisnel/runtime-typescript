//! The generic functions that a program reads without a call. Their code is compiled for the types of each use, so the
//! place that reads one has to tell them, as `values.map(same)` does. A constant without a type tells none: that is
//! `strict::generic-member`, also for a method of a class. A function whose code is the same for all its types is a
//! value like any other.

use rtc_swc::ast::{Callee, Class, ClassMember, Decorator, Expr, ObjectPat, OptChainBase, UnaryOp};
use rtc_swc::common::{Span, Spanned};

use crate::detached::is_function;
use crate::generic_members::GENERIC_MEMBER;
use crate::intern::{Interner, Place, Type, TypeId};
use crate::strict_rules::{Rules, assigned_member, strip};

/// The functions of the global scope whose type is generic and that have one code for every value.
const FOR_ANY: [&str; 3] = ["Boolean", "Number", "String"];

/// The members of a function that call it.
const CALLERS: [&str; 3] = ["apply", "bind", "call"];

/// The members that tell the context of a decorator from any other object.
const CONTEXT_MEMBERS: [&str; 4] = ["addInitializer", "kind", "metadata", "name"];

/// Notes the functions that `expr` uses without holding them, and reports the one that it reads when nothing tells its
/// types.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Call(call) => {
            if let Callee::Expr(callee) = &call.callee {
                settle(rules, callee);
            }
        }
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Call(call) => settle(rules, &call.callee),
            OptChainBase::Member(member) => settle(rules, &member.obj),
        },
        Expr::New(new) => settle(rules, &new.callee),
        Expr::TaggedTpl(tagged) => settle(rules, &tagged.tag),
        Expr::Unary(unary) if unary.op == UnaryOp::TypeOf => settle(rules, &unary.arg),
        Expr::Assign(assign) => {
            if let Some(member) = assigned_member(&assign.left) {
                settle(rules, &member.obj);
                // The property of a function is a name of the program, and each use of it is a call of that function.
                if holds_function(rules, &member.obj) {
                    settle(rules, &assign.right);
                }
            }
        }
        Expr::Ident(name) => value(rules, expr, name.span),
        Expr::Member(member) => {
            // The functions of the library have no code of their own for a `call`.
            let is_called = crate::detached::written(&member.prop).is_some_and(|name| CALLERS.contains(&name.as_str()));
            if !(is_called && is_of_global(rules, &member.obj)) {
                settle(rules, &member.obj);
            }
            value(rules, expr, member.span);
        }
        _ => {}
    }
}

/// Notes the functions that decorate `class` and its members, which are calls.
pub(crate) fn note_decorators(rules: &mut Rules<'_>, class: &Class) {
    let of_member = |member: &ClassMember| -> Vec<Decorator> {
        match member {
            ClassMember::Method(method) => method.function.decorators.clone(),
            ClassMember::PrivateMethod(method) => method.function.decorators.clone(),
            ClassMember::ClassProp(prop) => prop.decorators.clone(),
            ClassMember::PrivateProp(prop) => prop.decorators.clone(),
            ClassMember::AutoAccessor(accessor) => accessor.decorators.clone(),
            _ => Vec::new(),
        }
    };
    let all = class.decorators.iter().cloned().chain(class.body.iter().flat_map(of_member));
    all.for_each(|decorator| settle(rules, &decorator.expr));
}

fn settle(rules: &mut Rules<'_>, used: &Expr) {
    rules.used_functions.push(strip(used).span());
}

fn value(rules: &mut Rules<'_>, expr: &Expr, span: Span) {
    if rules.used_functions.contains(&span) || rules.is_reported(span) || is_left_out(rules, expr, span) {
        return;
    }
    if !(is_generic(rules, expr) || is_generic_method(rules, expr)) {
        return;
    }
    let is_told = rules.program.type_arguments_at(rules.file, span).is_some();
    if is_told || FOR_ANY.iter().any(|name| rules.is_global(expr, name)) {
        return;
    }
    report(rules, span);
}

/// Reports `expr`, read at `span`, when it is a member of `Object` that rt does not have.
fn is_left_out(rules: &mut Rules<'_>, expr: &Expr, span: Span) -> bool {
    let Expr::Member(member) = expr else { return false };
    let name = crate::detached::written(&member.prop).filter(|_| rules.is_global(&member.obj, "Object"));
    name.is_some_and(|name| crate::annex_b::object_value(rules, &name, span))
}

fn report(rules: &mut Rules<'_>, span: Span) {
    let shown = rules.source(span).to_owned();
    let message = format!("nothing tells the types of the generic function '{shown}'");
    rules.emit_at(GENERIC_MEMBER, span, message, "write a function that calls it".to_owned());
}

/// Reports the generic methods that `pattern` takes out of an object.
pub(crate) fn pattern_rule(rules: &mut Rules<'_>, pattern: &ObjectPat) {
    let Some(object) = rules.program.context_of(rules.file, pattern.span) else { return };
    for (name, span) in crate::detached::names(pattern) {
        if !rules.is_reported(span) && has_generic_method(rules, object, &name) {
            report(rules, span);
        }
    }
}

/// Reports the generic functions that `pattern` takes out of `global`, an object of the global scope.
pub(crate) fn global_rule(rules: &mut Rules<'_>, pattern: &ObjectPat, global: &Expr) {
    let Some(object) = rules.type_of(global) else { return };
    for (name, span) in crate::detached::names(pattern) {
        let program = rules.program;
        let types = rules.scratch.get_or_insert_with(|| program.types.clone());
        let held = types.object_properties(object).and_then(|all| all.into_iter().find(|one| one.name == name));
        let is_known = rules.is_reported(span)
            || rules.is_global(global, "Object") && crate::annex_b::object_value(rules, &name, span);
        let is_generic = held.is_some_and(|member| is_generic_type(rules, member.ty, true));
        if !is_known && (is_generic || is_generic_static(rules, global, &name)) {
            report(rules, span);
        }
    }
}

/// Whether `expr` is a function whose code depends on its type arguments. A decorator is not one: each `@` is a call.
fn is_generic(rules: &mut Rules<'_>, expr: &Expr) -> bool {
    let of_global = is_of_global(rules, expr);
    rules.type_of(expr).is_some_and(|ty| is_generic_type(rules, ty, of_global))
}

/// The same for a function of type `ty`, which may be a member `of_global`.
fn is_generic_type(rules: &mut Rules<'_>, ty: TypeId, of_global: bool) -> bool {
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let ty = types.expand(ty);
    let Type::Object { calls, .. } = types.get(ty).clone() else { return false };
    let decorates = calls.iter().flat_map(|call| &call.params).any(|param| is_decorator_context(types, param.ty));
    let needs_arguments = types.needs_type_arguments(ty);
    // One of the library with several signatures has a function for each call.
    let has_many = of_global && calls.len() > 1 && calls.iter().any(|call| !call.type_params.is_empty());
    !decorates && (needs_arguments || has_many)
}

/// Whether `expr` is a member of an object of the global scope, as `Object.freeze`.
fn is_of_global(rules: &Rules<'_>, expr: &Expr) -> bool {
    let Expr::Member(member) = strip(expr) else { return false };
    matches!(strip(&member.obj), Expr::Ident(name) if !rules.is_bound(name))
}

/// Whether `ty` is one of the `Class…DecoratorContext` of the library.
fn is_decorator_context(types: &mut Interner, ty: TypeId) -> bool {
    let properties = types.object_properties(ty).unwrap_or_default();
    CONTEXT_MEMBERS.iter().all(|name| properties.iter().any(|property| property.name == *name))
}

/// Whether `expr` reads a method with type parameters of a class of the program: the code of one is made for its calls.
fn is_generic_method(rules: &mut Rules<'_>, expr: &Expr) -> bool {
    let Expr::Member(member) = expr else { return false };
    let Some((object, name)) = rules.type_of(&member.obj).zip(crate::detached::written(&member.prop)) else {
        return false;
    };
    has_generic_method(rules, object, &name) || is_generic_static(rules, &member.obj, &name)
}

/// Whether the library compiles the static method `name` of the global class `owner` for the types of each call,
/// whatever its declaration says, as it does with `Response.json`.
fn is_generic_static(rules: &Rules<'_>, owner: &Expr, name: &str) -> bool {
    let Expr::Ident(global) = strip(owner) else { return false };
    let program = rules.program;
    let is_it = |class: &&crate::ir::ClassIr| class.name == *global.sym && program.is_core(class.file);
    let class = program.classes.iter().find(is_it).filter(|_| !rules.is_bound(global));
    let method = class.and_then(|class| class.statics.iter().find(|member| member.name == name));
    method.is_some_and(|method| match program.types.get(method.ty) {
        Type::Object { calls, .. } => calls.iter().any(|call| !call.type_params.is_empty()),
        _ => false,
    })
}

/// The same for the member `name` of an object of type `object`.
fn has_generic_method(rules: &mut Rules<'_>, object: TypeId, name: &str) -> bool {
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let property = types.object_properties(object).and_then(|all| all.into_iter().find(|one| one.name == name));
    property.filter(|property| property.place == Place::Prototype).is_some_and(|method| {
        let ty = types.expand(method.ty);
        matches!(types.get(ty), Type::Object { calls, .. } if calls.iter().any(|call| !call.type_params.is_empty()))
    })
}

/// Whether the value of `expr` is a function.
fn holds_function(rules: &mut Rules<'_>, expr: &Expr) -> bool {
    let Some(ty) = rules.type_of(expr) else { return false };
    let program = rules.program;
    is_function(rules.scratch.get_or_insert_with(|| program.types.clone()), ty)
}
