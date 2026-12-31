//! The object of a module where a value is asked for (`strict::module-value`): `draw(shapes)` with
//! `import * as shapes`. The compiler finds each member that the program names, and no object holds them.

use rtc_swc::ast::{Expr, Ident, MemberExpr, ObjectLit, Prop, PropOrSpread};

use crate::strict_rules::{Rules, strip};

/// Notes the name of the module that `member` reads from: there it is no value.
pub(crate) fn member_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    if let Expr::Ident(module) = strip(&member.obj) {
        rules.module_names.push(module.span);
    }
}

/// Reports `ident` when it is the name of a module and nothing is read from it.
pub(crate) fn ident_rule(rules: &mut Rules<'_>, ident: &Ident) {
    let symbol = rules.program.symbol_of(rules.file, ident).and_then(|symbol| rules.program.symbols.get(symbol));
    if symbol.is_none_or(|symbol| symbol.namespace.is_none()) || rules.module_names.contains(&ident.span) {
        return;
    }
    let message = "a module is not a value when the program runs".to_owned();
    let label = format!("'{}' names a module", ident.sym);
    rules.emit_at("strict::module-value", ident.span, message, label);
}

/// The same for the properties of `object` that a name alone writes: `{ shapes }`.
pub(crate) fn shorthand_rule(rules: &mut Rules<'_>, object: &ObjectLit) {
    for prop in &object.props {
        if let PropOrSpread::Prop(prop) = prop
            && let Prop::Shorthand(name) = prop.as_ref()
        {
            ident_rule(rules, name);
        }
    }
}
