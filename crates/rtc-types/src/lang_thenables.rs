//! The objects of a program with a `then` (009 FR-019): the functions of `std/lang/promise.ts` that make promises of
//! them join a program that has one, and what awaiting one gives.

use rtc_swc::ast::{AssignTarget, Expr, MemberProp, Prop, PropName, PropOrSpread, SimpleAssignTarget};
use rtc_syntax::walk_mut::change_expressions;

use crate::classes::prop_name;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program, SymbolId};

/// The module of the functions.
const MODULE: &str = "rt:lang/promise.ts";

/// The method that makes an object one to wait for.
const THEN: &str = "then";

/// The functions of `std/lang/promise.ts` that the compiler calls for an object of the program with a `then`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thenables {
    /// The one that gives the promise which stands for the object.
    pub adopted: SymbolId,
    /// The one that settles something else at the same time as that promise.
    pub forwarded: SymbolId,
}

/// Whether `text` has the word `then`, which a program with such an object writes.
pub(crate) fn is_written(text: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.match_indices(THEN)
        .any(|(at, _)| !text[..at].ends_with(is_part) && !text[at + THEN.len()..].starts_with(is_part))
}

/// Records the functions in `program` when one of its `modules` has an object with a `then`, and makes every module of
/// the program import theirs.
pub(crate) fn join(program: &mut Program, modules: &mut [ModuleIr]) {
    let Some(promises) = modules.iter().find(|module| module.name == MODULE) else { return };
    let named = |name: &str| {
        let found = promises.export_symbols.iter().find(|(export, _)| export == name);
        found.map(|(_, symbol)| program.target_of(*symbol))
    };
    let (Some(adopted), Some(forwarded)) = (named("adopted"), named("forwarded")) else { return };
    let file = promises.file;
    let mut own: Vec<&mut ModuleIr> = modules.iter_mut().filter(|m| !crate::lang::is_core(&m.name)).collect();
    if !has_class(program, &own) && !own.iter_mut().any(|module| writes_one(module)) {
        return;
    }
    program.thenables = Some(Thenables { adopted, forwarded });
    for module in own {
        if !module.imports.contains(&file) {
            module.imports.push(file);
            module.imports.sort_unstable();
        }
    }
}

fn has_class(program: &mut Program, own: &[&mut ModuleIr]) -> bool {
    let types = &mut program.types;
    let mut classes = program.classes.iter().filter(|class| own.iter().any(|module| module.file == class.file));
    classes.any(|class| {
        let properties = types.object_properties(class.instance).unwrap_or_default();
        properties.iter().any(|property| property.name == THEN)
    })
}

/// Whether an object literal of `module` has a `then`, or something writes one in an object.
fn writes_one(module: &mut ModuleIr) -> bool {
    let is_then = |key: &PropName| prop_name(key).is_some_and(|name| name == THEN);
    let has_then = |prop: &PropOrSpread| match prop {
        PropOrSpread::Spread(_) => false,
        PropOrSpread::Prop(prop) => match &**prop {
            Prop::Shorthand(name) => &*name.sym == THEN,
            Prop::KeyValue(prop) => is_then(&prop.key),
            Prop::Method(method) => is_then(&method.key),
            Prop::Getter(getter) => is_then(&getter.key),
            Prop::Setter(_) | Prop::Assign(_) => false,
        },
    };
    let mut found = false;
    change_expressions(&mut module.ast, &mut |expr| {
        found |= match expr {
            Expr::Object(object) => object.props.iter().any(has_then),
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Member(member)) => {
                    matches!(&member.prop, MemberProp::Ident(name) if &*name.sym == THEN)
                }
                _ => false,
            },
            _ => false,
        };
    });
    found
}

impl Interner {
    /// What awaiting a value of type `ty` gives, in a program without errors.
    pub(crate) fn settled(&mut self, ty: TypeId) -> TypeId {
        self.settled_within(ty, &mut Vec::new())
    }

    /// `open` holds the types whose `then` led here.
    fn settled_within(&mut self, ty: TypeId, open: &mut Vec<TypeId>) -> TypeId {
        let mut of = Vec::new();
        for member in self.members(ty) {
            let given = if open.contains(&member) { None } else { self.given_by_then(member) };
            of.push(given.map_or(member, |value| {
                open.push(member);
                let value = self.settled_within(value, open);
                open.pop();
                value
            }));
        }
        self.union(&of)
    }

    /// What the promise or the object with a `then` of type `ty` gives; none for any other value.
    fn given_by_then(&mut self, ty: TypeId) -> Option<TypeId> {
        if let Some(value) = self.promised(ty) {
            return Some(value);
        }
        let expanded = self.expand(ty);
        if !matches!(self.get(expanded), Type::Object { .. }) {
            return None;
        }
        let then = self.object_properties(ty)?.into_iter().find(|property| property.name == THEN)?;
        let callback = self.first_parameters(then.ty).into_iter().next()?;
        let present: Vec<TypeId> = self.members(callback).into_iter().filter(|ty| *ty != well_known::NULL).collect();
        let present = self.union(&present);
        let callback = self.without_undefined(present);
        self.first_parameters(callback).into_iter().next()
    }

    /// The type of the first parameter of each signature of the functions of type `ty`.
    fn first_parameters(&mut self, ty: TypeId) -> Vec<TypeId> {
        let expanded = self.expand(ty);
        let Type::Object { calls, .. } = self.get(expanded) else { return Vec::new() };
        calls.iter().map(|call| call.params.first().map_or(well_known::NEVER, |param| param.ty)).collect()
    }
}
