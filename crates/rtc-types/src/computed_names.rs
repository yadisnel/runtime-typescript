//! The computed keys of an object literal that do not name one property: `{ [name]: 1 }` with a `name` of type `string`
//! (`strict::dynamic-key`). The fields of an object have their places when the program compiles.

use rtc_swc::ast::{ComputedPropName, Expr, ObjectLit, Prop, PropName, PropOrSpread};
use rtc_swc::common::Spanned;

use crate::classes::prop_name;
use crate::codes::DYNAMIC_KEY;
use crate::intern::{TypeId, well_known};
use crate::strict_rules::Rules;

/// Reports each key of `object` that does not name one property.
pub(crate) fn check(rules: &mut Rules<'_>, object: &ObjectLit) {
    for prop in &object.props {
        let PropOrSpread::Prop(prop) = prop else { continue };
        let Some(PropName::Computed(key)) = key_of(prop).filter(|key| prop_name(key).is_none()) else { continue };
        if let Some(ty) = rules.type_of(&key.expr).filter(|ty| !names_one(rules, key, *ty)) {
            report(rules, key, ty);
        }
    }
}

fn key_of(prop: &Prop) -> Option<&PropName> {
    match prop {
        Prop::KeyValue(pair) => Some(&pair.key),
        Prop::Method(method) => Some(&method.key),
        Prop::Getter(getter) => Some(&getter.key),
        Prop::Setter(setter) => Some(&setter.key),
        Prop::Shorthand(_) | Prop::Assign(_) => None,
    }
}

/// Whether `key`, of type `ty`, names one property: its type is a literal one, or it is a symbol that the program knows.
fn names_one(rules: &Rules<'_>, key: &ComputedPropName, ty: TypeId) -> bool {
    let is_symbol = match crate::flow::unparenthesized(&key.expr) {
        Expr::Ident(name) => rules.program.unique_key(rules.file, name).is_some(),
        Expr::Member(member) => matches!(&*member.obj, Expr::Ident(object) if &*object.sym == "Symbol"),
        _ => false,
    };
    is_symbol || ty == well_known::ERROR || rules.program.types.literal_name(ty).is_some()
}

fn report(rules: &mut Rules<'_>, key: &ComputedPropName, ty: TypeId) {
    let types = &rules.program.types;
    let members = types.members(ty);
    let is_listed = members.len() > 1 && members.iter().all(|member| types.literal_name(*member).is_some());
    let (shown, written) = (types.display(ty), rules.source(key.expr.span()));
    let label = if is_listed {
        format!("'{written}' may be any of {shown}: make the object first, then write `object[{written}] = value`")
    } else {
        format!("'{written}' of type '{shown}' does not say which property the object has")
    };
    rules.emit_at(DYNAMIC_KEY, key.span, "the key of an object literal is known only when it runs".to_owned(), label);
}
