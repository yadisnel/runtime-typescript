//! Names that a program reads from a constant object (007 FR-001): in `const o = { a: { b: "c" } } as const`, the key
//! `[o.a.b]` is the name `c`, known before any type is.

use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp, ObjectLit, Pat, Prop, PropOrSpread, VarDeclarator};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::flow::unparenthesized;

/// The object that `const name = { … } as const` holds.
fn constant_object(declarator: &VarDeclarator) -> Option<&ObjectLit> {
    let is_plain = matches!(&declarator.name, Pat::Ident(name) if name.type_ann.is_none());
    let Expr::TsConstAssertion(constant) = unparenthesized(declarator.init.as_deref()?) else { return None };
    match unparenthesized(&constant.expr) {
        Expr::Object(object) if is_plain => Some(object),
        _ => None,
    }
}

/// The name that `value` gives as a key.
fn key_name(value: &Expr) -> Option<String> {
    match unparenthesized(value) {
        Expr::Lit(Lit::Str(text)) => Some(text.value.to_string_lossy().into_owned()),
        Expr::Lit(Lit::Num(number)) => Some(number.value.to_string()),
        _ => None,
    }
}

/// The names as keys of the parts of the constant object `declarator` declares, by their path from it (`o.a.b`).
pub(crate) fn keys_of_parts(declarator: &VarDeclarator) -> Vec<(String, String)> {
    let (Pat::Ident(name), Some(object)) = (&declarator.name, constant_object(declarator)) else { return Vec::new() };
    let mut keys = Vec::new();
    add_keys(&name.id.sym, object, &mut keys);
    keys
}

fn add_keys(path: &str, object: &ObjectLit, keys: &mut Vec<(String, String)>) {
    // What a spread gives may replace what is written before it.
    if object.props.iter().any(|prop| matches!(prop, PropOrSpread::Spread(_))) {
        return;
    }
    for prop in &object.props {
        let PropOrSpread::Prop(prop) = prop else { continue };
        let Prop::KeyValue(pair) = prop.as_ref() else { continue };
        let Some(name) = prop_name(&pair.key).filter(|name| !name.contains('.')) else { continue };
        let path = format!("{path}.{name}");
        match unparenthesized(&pair.value) {
            Expr::Object(inner) => add_keys(&path, inner, keys),
            value => keys.extend(key_name(value).map(|key| (path, key))),
        }
    }
}

/// `a.b.c` as written; none for a member read any other way.
fn path_of(member: &MemberExpr) -> Option<String> {
    let MemberProp::Ident(read) = &member.prop else { return None };
    match member.obj.as_ref() {
        Expr::Ident(name) => Some(format!("{}.{}", name.sym, read.sym)),
        Expr::Member(inner) => Some(format!("{}.{}", path_of(inner)?, read.sym)),
        _ => None,
    }
}

impl Checker {
    /// Keeps the object that `const name = { … } as const`, whose symbol is `index`, holds.
    pub(crate) fn record_const_object(&mut self, declarator: &VarDeclarator, index: usize) {
        if let Some(object) = constant_object(declarator) {
            self.declared.const_objects.insert(index, Expr::Object(object.clone()));
        }
    }

    /// The name that `member`, a read through a constant object, gives as a key.
    pub(crate) fn constant_part_name(&self, member: &MemberExpr) -> Option<String> {
        let pending = path_of(member).and_then(|path| self.declared.pending_keys.get(&path));
        pending.cloned().or_else(|| key_name(self.constant_part(member)?))
    }

    /// What is written for the property that `member` reads.
    fn constant_part(&self, member: &MemberExpr) -> Option<&Expr> {
        let object = match member.obj.as_ref() {
            Expr::Ident(name) => {
                let symbol = self.lookup(&name.sym)?;
                self.declared.const_objects.get(&self.symbols[symbol].alias.unwrap_or(symbol))?
            }
            Expr::Member(inner) => self.constant_part(inner)?,
            _ => return None,
        };
        let (Expr::Object(object), MemberProp::Ident(read)) = (unparenthesized(object), &member.prop) else {
            return None;
        };
        let mut found = None;
        for prop in &object.props {
            // What a spread or a computed name gives may replace what is written before it.
            let PropOrSpread::Prop(prop) = prop else { return None };
            if let Prop::KeyValue(pair) = prop.as_ref()
                && prop_name(&pair.key).is_some_and(|name| *name == *read.sym)
            {
                found = Some(&*pair.value);
            }
        }
        found
    }
}
