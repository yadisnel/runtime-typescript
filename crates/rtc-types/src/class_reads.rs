//! `C.prototype` and `value.constructor`, which give an object that rt does not have (`strict::prototype`). What a
//! program asks with them and rt knows stays: `value.constructor === C` and `Object.prototype.toString.call(value)`.

use rtc_swc::ast::{BinExpr, BinaryOp, Callee, Expr, MemberExpr, MemberProp};
use rtc_swc::common::Spanned;

use crate::intern::{Type, TypeId, well_known};
use crate::strict_rules::{Rules, strip};

const CODE: &str = "strict::prototype";

/// The member `name` that `expr` reads.
fn read<'e>(expr: &'e Expr, name: &str) -> Option<&'e MemberExpr> {
    match strip(expr) {
        Expr::Member(member) if matches!(&member.prop, MemberProp::Ident(prop) if &*prop.sym == name) => Some(member),
        _ => None,
    }
}

pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Call(call) => {
            if let Callee::Expr(callee) = &call.callee
                && let Some(prototype) = tag_of(callee)
                && rules.is_global(&prototype.obj, "Object")
            {
                rules.settled.push(prototype.span);
            }
        }
        Expr::Bin(test) if matches!(test.op, BinaryOp::EqEqEq | BinaryOp::NotEqEq) => class_test(rules, test),
        Expr::Member(member) if !rules.settled.contains(&member.span) && !rules.is_reported(member.span) => {
            if read(expr, "prototype").is_some() && is_class(rules, &member.obj) {
                let message = "an object of rt has no prototype to give or to read".to_owned();
                rules.emit_at(CODE, member.span, message, "call the method on an object of the class".to_owned());
            } else if read(expr, "constructor").is_some() && is_of_every_object(rules, member) {
                let message = "'constructor' gives a class that only runs tell".to_owned();
                let label = "compare it with a class: 'value.constructor === C'".to_owned();
                rules.emit_at(CODE, member.span, message, label);
            }
        }
        _ => {}
    }
}

/// The `Object.prototype` of `Object.prototype.toString.call`.
fn tag_of(callee: &Expr) -> Option<&MemberExpr> {
    read(&read(&read(callee, "call")?.obj, "toString")?.obj, "prototype")
}

/// Notes the `value.constructor` of a comparison with a class.
fn class_test(rules: &mut Rules<'_>, test: &BinExpr) {
    for (object, class) in [(&test.left, &test.right), (&test.right, &test.left)] {
        if read(object, "constructor").is_some() && names_class(rules, class) {
            rules.settled.push(strip(object).span());
        }
    }
}

/// Whether `expr` names a class of the program or one that `std/` writes for a global.
fn names_class(rules: &Rules<'_>, expr: &Expr) -> bool {
    let program = rules.program;
    match strip(expr) {
        Expr::This(_) => rules.type_of(expr).is_some_and(|ty| is_class_value(rules, ty)),
        Expr::Ident(name) if !rules.is_bound(name) => {
            program.classes.iter().any(|class| class.name == *name.sym && program.is_core(class.file))
        }
        Expr::Ident(_) => rules.type_of(expr).is_some_and(|ty| is_class_value(rules, ty)),
        _ => false,
    }
}

fn is_class_value(rules: &Rules<'_>, ty: TypeId) -> bool {
    rules.program.classes.iter().any(|class| class.value == ty) || matches!(rules.program.types.get(ty), Type::Class(_))
}

/// Whether `expr` is a class or a function, which have a `prototype` of their own.
fn is_class(rules: &mut Rules<'_>, expr: &Expr) -> bool {
    if matches!(strip(expr), Expr::Ident(name) if !rules.is_bound(name)) {
        return true;
    }
    let Some(ty) = rules.type_of(expr) else { return false };
    if is_class_value(rules, ty) {
        return true;
    }
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let ty = types.expand(ty);
    matches!(types.get(ty), Type::Object { calls, properties }
        if !calls.is_empty() && properties.iter().all(|property| property.name != "prototype"))
}

/// Whether `member` is the one that every object has, and none that a type of the program declares.
fn is_of_every_object(rules: &Rules<'_>, member: &MemberExpr) -> bool {
    let read = rules.type_of(&Expr::Member(member.clone()));
    let object = rules.type_of(&member.obj);
    read == Some(well_known::ERROR) && object.is_some_and(|object| object != well_known::ERROR)
}
