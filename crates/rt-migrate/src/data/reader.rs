//! How the conversions of the libraries of databases read the code of a project.

use rtc_swc::ast::{Expr, KeyValueProp, Lit, ObjectLit, Prop, PropName, PropOrSpread};

use super::facts::{Facts, Key, Origin, origin};
use crate::react::values::{member, method, peeled};
use crate::source::Read;

/// Why something is left.
pub type Left = &'static str;

/// The declarations of a project.
#[derive(Clone, Copy)]
pub struct Reader<'r, 'm> {
    pub modules: &'r [Read<'m>],
    pub facts: &'r [Facts<'m>],
}

/// The text of a literal.
pub fn literal(expr: &Expr) -> Option<String> {
    match peeled(expr) {
        Expr::Lit(Lit::Str(own)) => Some(own.value.to_string_lossy().into_owned()),
        Expr::Tpl(own) if own.exprs.is_empty() => {
            own.quasis.first()?.cooked.as_ref().map(|own| own.to_string_lossy().into_owned())
        }
        _ => None,
    }
}

/// An object with `name: name` for each `name` alone.
pub fn unfolded(own: &ObjectLit) -> ObjectLit {
    let one = |prop: &PropOrSpread| match prop {
        PropOrSpread::Prop(prop) if let Prop::Shorthand(name) = prop.as_ref() => {
            let (key, value) = (PropName::Ident(name.clone().into()), Box::new(Expr::Ident(name.clone())));
            PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp { key, value })))
        }
        own => own.clone(),
    };
    ObjectLit { span: own.span, props: own.props.iter().map(one).collect() }
}

/// The properties that an object has written, with their names.
pub fn properties(own: &ObjectLit) -> Option<Vec<(String, &Expr)>> {
    let one = |prop: &'_ PropOrSpread| {
        let PropOrSpread::Prop(prop) = prop else { return None };
        let Prop::KeyValue(own) = prop.as_ref() else { return None };
        let name = match &own.key {
            PropName::Ident(name) => name.sym.to_string(),
            PropName::Str(name) => name.value.to_string_lossy().into_owned(),
            _ => return None,
        };
        Some(name)
    };
    own.props
        .iter()
        .map(|prop| {
            let name = one(prop)?;
            let PropOrSpread::Prop(prop) = prop else { return None };
            if let Prop::KeyValue(own) = prop.as_ref() { Some((name, own.value.as_ref())) } else { None }
        })
        .collect()
}

impl Reader<'_, '_> {
    /// The constant that an expression names.
    pub fn constant(&self, file: usize, expr: &Expr) -> Option<Key> {
        let Expr::Ident(name) = peeled(expr) else { return None };
        match origin(self.facts, file, &name.sym) {
            Some(Origin::Own(key)) if self.facts[key.file].consts.contains_key(&key.name) => Some(key),
            _ => None,
        }
    }
}

/// The steps of a query from its database: a call has its arguments, and a member has none.
pub type Steps<'e> = Vec<(String, Option<Vec<&'e Expr>>)>;

/// The database of a chain and its steps.
pub fn steps(expr: &Expr) -> Option<(&Expr, Steps<'_>)> {
    let expr = peeled(expr);
    let (object, step) = if let Some((object, name, given)) = method(expr) {
        (object, (name, Some(given)))
    } else if let Some((object, name)) = member(expr) {
        (object, (name, None))
    } else {
        return matches!(expr, Expr::Ident(_)).then_some((expr, Vec::new()));
    };
    let (root, mut all) = steps(object)?;
    all.push(step);
    Some((root, all))
}
