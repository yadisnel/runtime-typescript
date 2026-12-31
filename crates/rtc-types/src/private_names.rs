//! The private names of a line of classes. `#count` of a class and `#count` of one that it
//! extends are two members, and what comes after the checker knows a member by its name: the one of the class that
//! extends gets a name of its own, which no program can write.

use std::collections::HashMap;

use rtc_swc::ast::{Class, Expr, Ident, PrivateName};
use rtc_swc::common::Span;
use rtc_syntax::walk_mut::{Change, change_module};

use crate::intern::{Access, Property};
use crate::ir::{ClassIr, ModuleIr};
use crate::lang_bases::ancestors;

/// The name of the member `name` of the class `owner` beside one of the same name of another class of its line.
fn beside(name: &str, owner: impl std::fmt::Display) -> String {
    format!("{name}@{owner}")
}

/// The members `inherited` by a class, then its `own`. One of the class with the name of an inherited one takes its place,
/// as a field declared again does in an object. A private name replaces none: the inherited one stays, with the name of
/// [`beside`].
pub(crate) fn with_own(inherited: Vec<Property>, mut own: Vec<Property>) -> Vec<Property> {
    let mut members = Vec::with_capacity(inherited.len() + own.len());
    for member in inherited {
        let Some(at) = own.iter().position(|mine| mine.name == member.name) else {
            members.push(member);
            continue;
        };
        match member.access {
            Access::Private(owner) if member.name.starts_with('#') => {
                members.push(Property { name: beside(&member.name, owner), ..member });
            }
            _ => members.push(own.remove(at)),
        }
    }
    members.extend(own);
    members
}

/// The one of `properties` that is the member `wanted`: a private one is the one of its class.
pub(crate) fn same_member<'a>(properties: &'a [Property], wanted: &Property) -> Option<&'a Property> {
    let named = properties.iter().find(|p| p.name == wanted.name);
    if !wanted.name.starts_with('#') || named.is_some_and(|p| p.access == wanted.access) {
        return named;
    }
    let is_same = |p: &&Property| p.access == wanted.access && written(&p.name) == written(&wanted.name);
    properties.iter().find(is_same).or(named)
}

/// The name that the program writes for the member `name`.
pub(crate) fn written(name: &str) -> &str {
    match name.split_once('@') {
        Some((written, _)) if name.starts_with('#') => written,
        _ => name,
    }
}

/// The new names of the private members of a class, by the ones they have; each starts with `#`.
type Names = HashMap<String, String>;

/// The new names that the members of each class need, by the index of the class.
pub(crate) fn separated(classes: &[ClassIr]) -> HashMap<usize, Names> {
    let mut out: HashMap<usize, Names> = HashMap::new();
    for (id, class) in classes.iter().enumerate() {
        let is_taken = |name: &str| ancestors(classes, id).any(|above| private(&classes[above]).any(|n| n == name));
        let names: Names =
            private(class).filter(|name| is_taken(name)).map(|name| (name.to_owned(), beside(name, id))).collect();
        if !names.is_empty() {
            out.insert(id, names);
        }
    }
    out
}

/// The private names that `class` declares.
fn private(class: &ClassIr) -> impl Iterator<Item = &str> {
    class.own.instance.iter().chain(&class.own.statics).map(String::as_str).filter(|name| name.starts_with('#'))
}

/// Writes in `modules` the new names `names` of the members of each class.
pub(crate) fn write(classes: &[ClassIr], modules: &mut [ModuleIr], names: &HashMap<usize, Names>) {
    for module in modules.iter_mut().filter(|module| names.keys().any(|id| classes[*id].file == module.file)) {
        let here = classes.iter().enumerate().filter(|(_, class)| class.file == module.file && class.library.is_none());
        let declared = here.map(|(id, class)| (class.decl, scope(class, names.get(&id)))).collect();
        change_module(&mut module.ast, &mut Writer { declared, around: Vec::new() });
    }
}

/// What each private name of `class` is written as inside it.
fn scope(class: &ClassIr, names: Option<&Names>) -> Names {
    let new = |name: &str| names.and_then(|names| names.get(name)).map_or(name, String::as_str).to_owned();
    private(class).map(|name| (name.to_owned(), new(name))).collect()
}

struct Writer {
    /// What the private names of each class are written as, by the place of its declaration.
    declared: HashMap<Span, Names>,
    /// Those of the classes around the point of the walk, the outer ones first.
    around: Vec<Names>,
}

impl Change for Writer {
    fn expr(&mut self, _expr: &mut Expr) {}

    fn enter_class(&mut self, name: Option<&Ident>, class: &Class) {
        let place = name.map_or(class.span, |name| name.span);
        self.around.push(self.declared.get(&place).cloned().unwrap_or_default());
    }

    fn leave_class(&mut self) {
        self.around.pop();
    }

    fn private_name(&mut self, name: &mut PrivateName) {
        let key = format!("#{}", name.name);
        if let Some(new) = self.around.iter().rev().find_map(|names| names.get(&key)) {
            name.name = new[1..].into();
        }
    }
}

/// Whether `member` is a private name of the class value that `members` are of: another class may lack it.
pub(crate) fn is_static(members: &[Property], member: &Property) -> bool {
    member.name.starts_with('#') && members.iter().any(|other| crate::intern::is_construct_key(&other.name))
}
