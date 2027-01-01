//! The members that rt leaves out of the objects of ECMAScript: those of Annex B, kept for old web
//! pages, and the ones of `Object` that read or change the shape of an object at run time. Each has what to write
//! instead.

use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp, ObjectLit};
use rtc_swc::common::{Span, Spanned};

use crate::inherited_members::written;
use crate::intern::{Type, TypeId};
use crate::strict_rules::Rules;

/// The code of a member of Annex B.
pub(crate) const ANNEX_B: &str = "strict::annex-b";

const HTML: &str = "write the element in JSX or in a template";
/// The members of `String.prototype`.
const STRING: [(&str, &str); 16] = [
    ("anchor", HTML),
    ("big", HTML),
    ("blink", HTML),
    ("bold", HTML),
    ("fixed", HTML),
    ("fontcolor", HTML),
    ("fontsize", HTML),
    ("italics", HTML),
    ("link", HTML),
    ("small", HTML),
    ("strike", HTML),
    ("sub", HTML),
    ("substr", "use 'slice'"),
    ("sup", HTML),
    ("trimLeft", "use 'trimStart'"),
    ("trimRight", "use 'trimEnd'"),
];
/// The members of `Date.prototype`, which the declarations of the official compiler do not have.
const DATE: [(&str, &str); 3] =
    [("getYear", "use 'getFullYear'"), ("setYear", "use 'setFullYear'"), ("toGMTString", "use 'toUTCString'")];
/// The members of `Object.prototype`, which the declarations of the official compiler do not have.
const OBJECT: [(&str, &str); 4] = [
    ("__defineGetter__", "declare a getter in a class"),
    ("__defineSetter__", "declare a setter in a class"),
    ("__lookupGetter__", "read the field by its name"),
    ("__lookupSetter__", "write the field by its name"),
];
const GLOBALS: [(&str, &str); 2] = [("escape", "use 'encodeURIComponent'"), ("unescape", "use 'decodeURIComponent'")];

const DESCRIPTORS: &str = "the fields of an object and how each one works are fixed when it is compiled";
const PARENT: &str = "an object of rt has no prototype to give or to read";
const KEYED: &str = "the result has a field for each key found at run time";
/// The members of `Object` that rt does not have, each with its code and the reason.
const OF_OBJECT: [(&str, &str, &str); 14] = [
    ("create", "strict::prototype", PARENT),
    ("defineProperties", "strict::prototype", CHANGED),
    ("defineProperty", "strict::prototype", CHANGED),
    ("fromEntries", "strict::index-signature", KEYED),
    ("getOwnPropertyDescriptor", "strict::prototype", DESCRIPTORS),
    ("getOwnPropertyDescriptors", "strict::prototype", DESCRIPTORS),
    ("getOwnPropertyNames", "strict::prototype", DESCRIPTORS),
    ("getOwnPropertySymbols", "strict::prototype", DESCRIPTORS),
    ("getPrototypeOf", "strict::prototype", PARENT),
    ("groupBy", "strict::index-signature", KEYED),
    ("isExtensible", "strict::prototype", DESCRIPTORS),
    ("isSealed", "strict::prototype", DESCRIPTORS),
    ("preventExtensions", "strict::prototype", DESCRIPTORS),
    ("seal", "strict::prototype", DESCRIPTORS),
];
const CHANGED: &str = "changing a prototype changes the shape of every object that uses it";

fn find(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(member, _)| *member == name).map(|(_, instead)| *instead)
}

/// Whether `name` is a member of Annex B that the declaration of `String` has.
pub(crate) fn is_of_string(name: &str) -> bool {
    find(&STRING, name).is_some()
}

fn message(name: &str) -> String {
    format!("'{name}' is for old web pages, and rt does not have it")
}

/// The message and what to write instead of the member `name` of Annex B, of a `Date` or of any object, that the
/// official compiler does not know either.
pub(crate) fn undeclared(is_date: bool, name: &str) -> Option<(String, String)> {
    let instead = find(&OBJECT, name).or_else(|| if is_date { find(&DATE, name) } else { None })?;
    Some((message(name), instead.to_owned()))
}

/// The name that a member expression reads, by a dot or by a literal in brackets.
pub(crate) fn name_of(member: &MemberExpr) -> Option<(String, Span)> {
    match &member.prop {
        MemberProp::Ident(name) => Some((name.sym.to_string(), name.span)),
        MemberProp::Computed(key) => match key.expr.as_ref() {
            Expr::Lit(Lit::Str(text)) => Some((text.value.to_string_lossy().into_owned(), key.expr.span())),
            _ => None,
        },
        MemberProp::PrivateName(_) => None,
    }
}

/// A member of Annex B of a string or of a regular expression.
pub(crate) fn member_rule(rules: &mut Rules<'_>, member: &MemberExpr) {
    let Some((name, at)) = name_of(member) else { return };
    let instead = find(&STRING, &name).or_else(|| (name == "compile").then_some("make another 'RegExp'"));
    let Some(instead) = instead else { return };
    let Some(ty) = rules.type_of(&member.obj) else { return };
    let types = &rules.program.types;
    let is_text = |ty| matches!(types.get(ty), Type::String | Type::Template { .. } | Type::StringLiteral(_));
    let is_owner = types.members(ty).into_iter().any(|ty| match name.as_str() {
        "compile" => rules.type_name(ty) == "RegExp",
        _ => is_text(ty) || rules.type_name(ty) == "String",
    });
    if is_owner {
        rules.emit_at(ANNEX_B, at, message(&name), instead.to_owned());
    }
}

/// A literal given as a `RegExp`: the interface asks for `compile`, which is of Annex B.
pub(crate) fn literal_rule(rules: &mut Rules<'_>, object: &ObjectLit, ty: TypeId) {
    if rules.type_name(ty) != "RegExp" {
        return;
    }
    let compile = object.props.iter().filter_map(written).find(|(name, _)| name == "compile");
    if let Some((name, at)) = compile {
        rules.emit_at(ANNEX_B, at, message(&name), "make a 'RegExp' from a pattern".to_owned());
    }
}

/// `escape` and `unescape`, called or not.
pub(crate) fn global_rule(rules: &mut Rules<'_>, expr: &Expr) {
    let Expr::Ident(ident) = expr else { return };
    if let Some(instead) = find(&GLOBALS, &ident.sym).filter(|_| rules.is_global(expr, &ident.sym)) {
        rules.emit_at(ANNEX_B, ident.span, message(&ident.sym), instead.to_owned());
    }
}

/// Reports at `span` the member `name` of `Object`, held as a value, when rt does not have it.
pub(crate) fn object_value(rules: &mut Rules<'_>, name: &str, span: Span) -> bool {
    let found = of_object(name).or_else(|| (name == "setPrototypeOf").then_some(("strict::prototype", CHANGED)));
    if let Some((code, why)) = found {
        rules.emit_at(code, span, why.to_owned(), format!("rt has no 'Object.{name}'"));
    }
    found.is_some()
}

/// Why rt does not have the member `name` of `Object`, with the code.
pub(crate) fn of_object(name: &str) -> Option<(&'static str, &'static str)> {
    OF_OBJECT.iter().find(|(member, ..)| *member == name).map(|(_, code, why)| (*code, *why))
}
