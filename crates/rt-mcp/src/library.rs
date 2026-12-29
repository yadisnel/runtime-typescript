//! What a program has without an import: the language and the web standards, from the declarations that the checker
//! reads. An object with a constructor is one symbol, and so is each of its members.

use std::collections::HashMap;

use rt_doc::declared::{Declared, line, whole};
use rt_lsp::handlers::bytes_of;
use rt_lsp::outline::What;
use rtc_swc::ast::{Decl, Expr, Module, ModuleItem, Pat, Stmt, TsEntityName, TsInterfaceDecl, TsType, TsTypeElement};
use rtc_syntax::parse::{FileKind, parse_file};

/// The declarations of the checker (007 FR-008).
const TEXTS: [&str; 3] = [
    include_str!("../../rtc-types/data/lib.d.ts"),
    include_str!("../../rtc-types/data/globals.d.ts"),
    include_str!("../../rtc-types/data/web.d.ts"),
];

/// Every symbol of the library.
pub(crate) fn symbols() -> Vec<Declared> {
    let parsed = TEXTS.iter().filter_map(|text| Some((*text, parse_file(text.as_bytes(), FileKind::Dts).program?)));
    parsed.flat_map(|(text, module)| of_file(text, &module)).collect()
}

/// The symbols of a file, with the declarations of one name together.
#[derive(Default)]
struct Found(Vec<Declared>);

impl Found {
    fn add(&mut self, name: String, what: What, signature: String) {
        match self.0.iter_mut().find(|known| known.name == name) {
            Some(known) => known.signature = format!("{}\n{signature}", known.signature),
            None => self.0.push(Declared::plain(name, what, signature)),
        }
    }

    /// The members of an object, each after `owner`: `Array.prototype` or `Array`. What makes a value of the object, or
    /// calls it, is of the object itself.
    fn members(&mut self, text: &str, object: &str, owner: &str, members: &[TsTypeElement]) {
        for member in members {
            let signature = line(text, bytes_of(member));
            match member {
                TsTypeElement::TsConstructSignatureDecl(_) => {
                    let rest = signature.strip_prefix("new").unwrap_or(&signature).trim_start();
                    self.add(object.to_owned(), What::Const, format!("new {object}{rest}"));
                }
                TsTypeElement::TsCallSignatureDecl(_) => {
                    self.add(object.to_owned(), What::Const, format!("{object}{signature}"));
                }
                _ => {
                    if let Some(name) = key(member).filter(|name| *name != "prototype") {
                        self.add(format!("{owner}.{name}"), What::Property, signature);
                    }
                }
            }
        }
    }
}

/// The name of a member; none for one whose name is computed, as `[Symbol.iterator]`.
fn key(member: &TsTypeElement) -> Option<&str> {
    let (key, computed) = match member {
        TsTypeElement::TsPropertySignature(it) => (&it.key, it.computed),
        TsTypeElement::TsGetterSignature(it) => (&it.key, it.computed),
        TsTypeElement::TsMethodSignature(it) => (&it.key, it.computed),
        _ => return None,
    };
    match key.as_ref() {
        Expr::Ident(ident) if !computed => Some(&ident.sym),
        _ => None,
    }
}

/// The interfaces of a file, by their name.
type Interfaces<'a> = HashMap<&'a str, &'a TsInterfaceDecl>;

/// The members of a variable that is an object of its own, and the interface that has them when it is not written in
/// place; none for a value of a type that other values have too, as `crypto`.
fn object<'a>(name: &str, ty: &'a TsType, all: &Interfaces<'a>) -> Option<(&'a [TsTypeElement], Option<&'a str>)> {
    match ty {
        TsType::TsTypeLit(literal) => Some((&literal.members, None)),
        TsType::TsTypeRef(reference) => {
            let TsEntityName::Ident(of) = &reference.type_name else { return None };
            let of = &*of.sym;
            let is_own = of == name || of.strip_suffix("Constructor") == Some(name);
            is_own.then(|| (all.get(of).map_or(&[][..], |interface| &interface.body.body), Some(of)))
        }
        _ => None,
    }
}

fn of_file(text: &str, module: &Module) -> Vec<Declared> {
    let decls: Vec<&Decl> = module
        .body
        .iter()
        .filter_map(|item| match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
            _ => None,
        })
        .collect();
    let interfaces: Interfaces<'_> = decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::TsInterface(interface) => Some((&*interface.id.sym, &**interface)),
            _ => None,
        })
        .collect();
    let mut found = Found::default();
    // The interfaces whose members are symbols already.
    let mut shown: Vec<&str> = Vec::new();
    for decl in &decls {
        let Decl::Var(var) = decl else { continue };
        for declarator in &var.decls {
            let Pat::Ident(ident) = &declarator.name else { continue };
            let (name, Some(ty)) = (&*ident.id.sym, &ident.type_ann) else { continue };
            let Some((members, of)) = object(name, &ty.type_ann, &interfaces) else {
                found.add(name.to_owned(), What::Const, format!("const {}", line(text, bytes_of(declarator))));
                continue;
            };
            found.members(text, name, name, members);
            if let Some(values) = interfaces.get(name).filter(|_| of != Some(name)) {
                found.members(text, name, &format!("{name}.prototype"), &values.body.body);
            }
            shown.extend(of.into_iter().chain([name]));
        }
    }
    for decl in &decls {
        match decl {
            Decl::Fn(function) => found.add(function.ident.sym.to_string(), What::Function, whole(text, decl)),
            Decl::TsTypeAlias(alias) => found.add(alias.id.sym.to_string(), What::Alias, whole(text, decl)),
            Decl::TsInterface(interface) if !shown.contains(&&*interface.id.sym) => {
                found.add(interface.id.sym.to_string(), What::Interface, whole(text, decl));
            }
            _ => {}
        }
    }
    found.0
}
