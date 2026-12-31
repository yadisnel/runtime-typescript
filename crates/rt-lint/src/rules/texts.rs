//! `lint::object-to-string`: the text of an object whose type declares no `toString`, which is `[object Object]`.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{AssignOp, BinaryOp, Callee, Expr, MemberExpr, MemberProp, OptChainBase};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Access, Property, Type, TypeId, is_construct_key};

use crate::module::{Module, bare, bounds};
use crate::names::member_name;

/// How many aliases and constraints a type may go through: a cycle of them, which is an error, ends there.
const MAX_STEPS: usize = 16;
const TO_STRING: &str = "toString";
/// The method that gives the text of what an object holds, in `Bytes` for one.
const TO_TEXT: &str = "toText";
const TO_PRIMITIVE: &str = "[Symbol.toPrimitive]";
const TO_STRING_TAG: &str = "[Symbol.toStringTag]";

/// How a value becomes a text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// `value.toString()`.
    Called,
    /// `String(value)`, `${value}` or `"" + value`.
    Converted,
    /// `text += value`, which `strict::object-coercion` does not look at.
    Added,
}

/// The type arguments of the alias or the interface that a type is written in.
struct Within<'s> {
    params: Vec<u32>,
    args: &'s [TypeId],
    outer: Option<&'s Self>,
}

/// The objects that the module turns into a text.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for expr in &module.nodes.exprs {
        match expr {
            Expr::Tpl(template) => template.exprs.iter().for_each(|part| converted(module, part, out)),
            Expr::Bin(binary) if binary.op == BinaryOp::Add => {
                if is_text(module, &binary.left) || is_text(module, &binary.right) {
                    converted(module, &binary.left, out);
                    converted(module, &binary.right, out);
                }
            }
            Expr::Assign(assign) if assign.op == AssignOp::AddAssign && is_text(module, expr) => {
                out.extend(judge(module, &assign.right, (How::Added, assign.right.span())));
            }
            Expr::Call(_) | Expr::OptChain(_) => call(module, expr, out),
            _ => {}
        }
    }
}

fn is_text(module: &Module<'_>, expr: &Expr) -> bool {
    module.type_of(expr).is_some_and(|ty| module.program.types.get(ty).is_text())
}

fn converted(module: &Module<'_>, value: &Expr, out: &mut Vec<Diagnostic>) {
    out.extend(judge(module, value, (How::Converted, value.span())));
}

/// `String(value)` and `value.toString()`.
fn call(module: &Module<'_>, expr: &Expr, out: &mut Vec<Diagnostic>) {
    let Some(callee) = callee(expr) else { return };
    if let Some(member) = member(callee) {
        if member_name(&member.prop) == Some(TO_STRING) {
            let found = judge(module, &member.obj, (How::Called, member.prop.span()));
            out.extend(found.map(|found| rewritten(module, found, member)));
        }
    } else if module.is_global(callee, "String")
        && let Expr::Call(call) = expr
        && let Some(value) = call.args.first().filter(|value| value.spread.is_none())
    {
        converted(module, &value.expr, out);
    }
}

fn callee(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Call(call) => match &call.callee {
            Callee::Expr(callee) => Some(bare(callee)),
            _ => None,
        },
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Call(call) => Some(bare(&call.callee)),
            OptChainBase::Member(_) => None,
        },
        _ => None,
    }
}

fn member(callee: &Expr) -> Option<&MemberExpr> {
    match callee {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        _ => None,
    }
}

fn judge(module: &Module<'_>, value: &Expr, (how, place): (How, Span)) -> Option<Diagnostic> {
    let ty = module.type_of(value)?;
    if how == How::Converted && is_of_the_compiler(module, ty) {
        return None;
    }
    let object = textless(module, ty, how, None, MAX_STEPS)?;
    let name = module.program.types.display(object);
    let message = format!("`{name}` declares no `toString`, so its text does not say what it holds");
    Some(module.finding(Code::LintObjectToString, message, place, "the text of any object"))
}

/// The finding with `toText` in the place of `toString`, when each object the value may be has that method.
fn rewritten(module: &Module<'_>, found: Diagnostic, member: &MemberExpr) -> Diagnostic {
    let types = &module.program.types;
    let members = module.type_of(&member.obj).map(|ty| types.members(ty)).unwrap_or_default();
    let is_nothing = |ty: TypeId| matches!(types.get(ty), Type::Null | Type::Undefined);
    let all = members.into_iter().filter(|ty| !is_nothing(*ty)).all(|ty| has_text(module, ty));
    if !all || !matches!(member.prop, MemberProp::Ident(_)) {
        return found;
    }
    let (start, end) = bounds(&member.prop);
    found.edit(module.span(start, end), TO_TEXT)
}

/// Whether an object of `ty` has a `toText` that anybody may call without arguments and that gives a text.
fn has_text(module: &Module<'_>, ty: TypeId) -> bool {
    let types = &module.program.types;
    let Type::Object { properties, .. } = types.get(ty) else { return false };
    let Some(method) = properties.iter().find(|property| property.name == TO_TEXT) else { return false };
    let Type::Object { calls, .. } = types.get(method.ty) else { return false };
    let gives = calls.iter().any(|call| call.min_args() == 0 && types.get(call.ret).is_text());
    gives && !method.optional && method.access == Access::Public
}

/// Whether the conversion is an error of the compiler, `strict::object-coercion`: that of an instance of a class.
fn is_of_the_compiler(module: &Module<'_>, ty: TypeId) -> bool {
    let tagged = |properties: &[Property]| properties.iter().any(|property| property.name == TO_STRING_TAG);
    let is_tagged = matches!(module.program.types.get(ty), Type::Object { properties, .. } if tagged(properties));
    !is_tagged && module.program.class_of_instance(ty).is_some()
}

/// The first type among those a value of `ty` may have that is an object without a text of its own. A type that says
/// nothing of the value, such as `unknown`, `object` or `{}`, is
/// none.
fn textless(module: &Module<'_>, ty: TypeId, how: How, within: Option<&Within<'_>>, steps: usize) -> Option<TypeId> {
    let steps = steps.checked_sub(1)?;
    let types = &module.program.types;
    match types.get(ty) {
        Type::Object { properties, calls } => {
            let is_known = !properties.is_empty() && calls.is_empty();
            (is_known && !properties.iter().any(|property| gives_text(&property.name, how))).then_some(ty)
        }
        Type::Union(members) => members.iter().find_map(|member| textless(module, *member, how, within, steps)),
        Type::Intersection(parts) => {
            parts.iter().all(|part| textless(module, *part, how, within, steps).is_some()).then_some(ty)
        }
        Type::Instance { generic, args } => {
            let inside = Within { params: types.generic_params(*generic), args, outer: within };
            textless(module, types.generic_body(*generic), how, Some(&inside), steps).map(|_| ty)
        }
        Type::Param(param) => {
            let given = within.and_then(|within| {
                let at = within.params.iter().position(|own| own == param)?;
                Some((*within.args.get(at)?, within.outer))
            });
            let (ty, within) = given.or_else(|| Some((types.constraint(*param)?, None)))?;
            textless(module, ty, how, within, steps)
        }
        _ => None,
    }
}

/// Whether an object with the member `name` has a text of its own, or is a function.
fn gives_text(name: &str, how: How) -> bool {
    name == TO_STRING || (how != How::Called && name == TO_PRIMITIVE) || is_construct_key(name)
}
