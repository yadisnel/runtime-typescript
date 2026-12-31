//! The members that a type declares and its object only inherits from `Object`, as in
//! `const sized: { valueOf(): unknown } = {}`. The objects of rt have no prototype with functions, so there is none to call
//! or to read. Where the name is of a constant that holds a literal or a new object, the program tells so, and it is an
//! error (`strict::inherited-member`); behind any other name the read throws. `toString()` and `toLocaleString()` have a
//! text to give. `hasOwnProperty` and `propertyIsEnumerable` that no type of the program declares are the same error,
//! with `Object.hasOwn` in their place.

use std::collections::BTreeSet;

use rtc_swc::ast::{
    CallExpr, Callee, Expr, MemberExpr, MemberProp, Pat, Prop, PropOrSpread, UnaryOp, VarDecl, VarDeclKind,
};
use rtc_swc::common::{Span, Spanned};

use crate::class_reads::OWN_TESTS;
use crate::intern::well_known;
use crate::strict_rules::{Rules, strip};

/// The code of the error.
const INHERITED_MEMBER: &str = "strict::inherited-member";

/// The methods that every object inherits.
const INHERITED: [&str; 6] =
    ["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"];

/// Those that give a text when they are called without arguments.
const TEXTS: [&str; 2] = ["toLocaleString", "toString"];

/// What the walk of a module knows of its constants and of its calls.
#[derive(Debug, Default)]
pub(crate) struct Known {
    /// Those of these members that the object of a constant has of its own, by the place of the name of the constant.
    constants: Vec<(Span, BTreeSet<String>)>,
    /// The members that a call without arguments takes a text from.
    texts: Vec<Span>,
    /// The `value.hasOwnProperty` that a program asks with and rt knows: the one that `call` calls, and that of a
    /// `typeof`.
    pub(crate) asked: Vec<Span>,
}

/// The name of a property that a literal writes, and where.
pub(crate) fn written(prop: &PropOrSpread) -> Option<(String, Span)> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    let key = match &**prop {
        Prop::Shorthand(name) => return Some((name.sym.to_string(), name.span)),
        Prop::KeyValue(pair) => &pair.key,
        Prop::Method(method) => &method.key,
        Prop::Getter(getter) => &getter.key,
        Prop::Setter(_) | Prop::Assign(_) => return None,
    };
    Some((crate::classes::prop_name(key)?, key.span()))
}

/// Those of these members that the object `made` makes has of its own; none when it is no literal nor a new object, or a
/// literal copies another object.
fn own(rules: &Rules<'_>, made: &Expr) -> Option<BTreeSet<String>> {
    let names: BTreeSet<String> = match strip(made) {
        Expr::Object(object) if object.props.iter().all(|prop| matches!(prop, PropOrSpread::Prop(_))) => {
            object.props.iter().filter_map(written).map(|(name, _)| name).collect()
        }
        Expr::New(new) => {
            let ty = rules.type_of(strip(made)).filter(|_| matches!(strip(&new.callee), Expr::Ident(_)))?;
            rules.program.types.declared_properties(ty).into_iter().map(|property| property.name).collect()
        }
        _ => return None,
    };
    Some(names.into_iter().filter(|name| INHERITED.contains(&name.as_str())).collect())
}

/// Notes the constants of `var` that hold a literal or a new object.
pub(crate) fn note_constants(rules: &mut Rules<'_>, var: &VarDecl) {
    if var.kind != VarDeclKind::Const {
        return;
    }
    for declarator in &var.decls {
        let (Pat::Ident(name), Some(init)) = (&declarator.name, &declarator.init) else { continue };
        if let Some(own) = own(rules, init) {
            rules.inherited.constants.push((name.id.span, own));
        }
    }
}

/// Notes the member that `call` takes a text from.
fn note_text(rules: &mut Rules<'_>, call: &CallExpr) {
    if let Callee::Expr(callee) = &call.callee
        && call.args.is_empty()
        && let Expr::Member(member) = strip(callee)
        && matches!(&member.prop, MemberProp::Ident(name) if TEXTS.contains(&&*name.sym))
    {
        rules.inherited.texts.push(member.span);
    }
}

/// Reports a `value.hasOwnProperty` that only `Object` declares.
fn own_test_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let MemberProp::Ident(name) = &member.prop else { return };
    // `Object.prototype` has them, and `strict::prototype` reports what rt has not of it.
    let is_of_prototype = matches!(strip(&member.obj), Expr::Member(object)
        if matches!(&object.prop, MemberProp::Ident(name) if &*name.sym == "prototype"));
    if !OWN_TESTS.contains(&&*name.sym)
        || is_of_prototype
        || rules.is_reported(member.span)
        || rules.inherited.asked.contains(&member.span)
    {
        return;
    }
    let Some(object) = rules.type_of(&member.obj).filter(|ty| *ty != well_known::ERROR) else { return };
    let program = rules.program;
    let types = rules.scratch.get_or_insert_with(|| program.types.clone());
    let is_declared = types.members(object).into_iter().all(|member| {
        let member = types.expand(member);
        types.declared_properties(member).iter().any(|property| *property.name == *name.sym)
    });
    if !is_declared {
        let message = format!("the objects of rt inherit no '{}'", name.sym);
        rules.emit_at(INHERITED_MEMBER, name.span, message, "write 'Object.hasOwn(value, name)'".to_owned());
    }
}

/// Reports `member` when its object has none of its own.
fn member_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let MemberProp::Ident(name) = &member.prop else { return };
    if !INHERITED.contains(&&*name.sym) || rules.inherited.texts.contains(&member.span) {
        return;
    }
    let Expr::Ident(object) = strip(&member.obj) else { return };
    let Some(symbol) = rules.program.symbol_of(rules.file, object) else { return };
    let declared = &rules.program.symbols[symbol];
    let known = rules.inherited.constants.iter().find(|(at, _)| declared.file == rules.file && declared.decl == *at);
    if known.is_none_or(|(_, own)| own.contains(&*name.sym)) {
        return;
    }
    let is_told = rules.type_of(&member.obj).is_some_and(|ty| {
        rules.program.types.declared_properties(ty).iter().any(|property| *property.name == *name.sym)
    });
    if is_told {
        let message = format!("the object of '{}' has no '{}' of its own", object.sym, name.sym);
        rules.emit_at(INHERITED_MEMBER, name.span, message, "only its type declares it".to_owned());
    }
}

/// The rule for `expr`.
pub(crate) fn rule(rules: &mut Rules<'_>, expr: &Expr) {
    match expr {
        Expr::Call(call) => note_text(rules, call),
        // `strict::detached-method` settles the `typeof` of a method whose text it knows.
        Expr::Unary(unary) if unary.op == UnaryOp::TypeOf && rules.settled.contains(&strip(&unary.arg).span()) => {
            rules.inherited.asked.push(strip(&unary.arg).span());
        }
        Expr::Member(member) => {
            own_test_rule(rules, member);
            member_rule(rules, member);
        }
        _ => {}
    }
}
