//! What each file declares, imports and exports, for the names of a library that go from a file to another one.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use rtc_swc::ast::{
    Decl, ExportSpecifier, Expr, ImportSpecifier, ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt, TsType, VarDecl,
    VarDeclKind,
};

use crate::edits::range;
use crate::place::resolved;
use crate::react::names::Alias;
use crate::source::Read;

/// How many files a name may go through.
const STEPS: usize = 16;
const DEFAULT: &str = "default";
/// The name of the whole of a package.
const ALL: &str = "*";

/// Where a name of a file comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A declaration of the project: its file and its name there.
    Own(Key),
    /// What a package exports, by the names of both. `*` is the package itself.
    Package(String, String),
}

/// A name that a file declares.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub file: usize,
    pub name: String,
}

/// A constant or a type of the first level of a file.
pub struct Declared<'m, T> {
    pub value: &'m T,
    pub at: Range<usize>,
    pub is_exported: bool,
}

/// The names of a file.
#[derive(Default)]
pub struct Facts<'m> {
    imports: HashMap<String, (Option<usize>, String, String)>,
    /// What each exported name is in the file.
    exports: HashMap<String, String>,
    /// The exported names of other files.
    passed: HashMap<String, (usize, String)>,
    /// The files whose names it exports, all of them.
    whole: Vec<usize>,
    pub consts: HashMap<String, Declared<'m, Expr>>,
    pub types: HashMap<String, Declared<'m, TsType>>,
    pub interfaces: HashMap<String, &'m rtc_swc::ast::TsInterfaceDecl>,
    /// Every name of its first level.
    pub names: HashSet<String>,
}

pub fn exported(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}

/// The names of each file. The specifiers may start with `alias`.
pub fn facts<'m>(modules: &'m [Read<'m>], alias: Option<&Alias>) -> Vec<Facts<'m>> {
    let places: HashMap<&str, usize> = modules.iter().enumerate().map(|(at, module)| (module.path, at)).collect();
    let found = |from: &str, specifier: &str| {
        let is_there = |path: &str| places.contains_key(path);
        let path = match alias {
            Some(alias) => alias.found(from, specifier, is_there),
            None if specifier.starts_with('.') => resolved(from, specifier, is_there),
            None => None,
        };
        path.map(|path| places[path.as_str()])
    };
    modules.iter().map(|module| of(module, |specifier| found(module.path, specifier))).collect()
}

fn of<'m>(module: &'m Read<'m>, found: impl Fn(&str) -> Option<usize>) -> Facts<'m> {
    let mut out = Facts::default();
    for item in &module.ast.body {
        match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => out.declare(decl, range(item), false),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(own)) => out.declare(&own.decl, range(item), true),
            ModuleItem::ModuleDecl(ModuleDecl::Import(own)) => {
                let package = own.src.value.to_string_lossy().into_owned();
                let file = found(&package);
                for specifier in &own.specifiers {
                    let (local, name) = match specifier {
                        ImportSpecifier::Named(own) => {
                            let name = own.imported.as_ref().map_or_else(|| own.local.sym.to_string(), exported);
                            (&own.local, name)
                        }
                        ImportSpecifier::Default(own) => (&own.local, DEFAULT.to_owned()),
                        ImportSpecifier::Namespace(own) => (&own.local, ALL.to_owned()),
                    };
                    out.names.insert(local.sym.to_string());
                    out.imports.insert(local.sym.to_string(), (file, package.clone(), name));
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(own)) => {
                let file = own.src.as_ref().map(|source| found(&source.value.to_string_lossy()));
                for specifier in &own.specifiers {
                    let ExportSpecifier::Named(own) = specifier else { continue };
                    let local = exported(&own.orig);
                    let name = own.exported.as_ref().map_or_else(|| local.clone(), exported);
                    match file {
                        None => drop(out.exports.insert(name, local)),
                        Some(Some(file)) => drop(out.passed.insert(name, (file, local))),
                        Some(None) => {}
                    }
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(own)) => {
                out.whole.extend(found(&own.src.value.to_string_lossy()));
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(own)) => {
                if let Expr::Ident(name) = own.expr.as_ref() {
                    out.exports.insert(DEFAULT.to_owned(), name.sym.to_string());
                }
            }
            _ => {}
        }
    }
    out
}

impl<'m> Facts<'m> {
    fn declare(&mut self, decl: &'m Decl, at: Range<usize>, is_exported: bool) {
        let mut name = |name: &str| {
            self.names.insert(name.to_owned());
            if is_exported {
                self.exports.insert(name.to_owned(), name.to_owned());
            }
        };
        match decl {
            Decl::Fn(own) => name(&own.ident.sym),
            Decl::Class(own) => name(&own.ident.sym),
            Decl::TsEnum(own) => name(&own.id.sym),
            Decl::TsInterface(own) => {
                name(&own.id.sym);
                self.interfaces.insert(own.id.sym.to_string(), own);
            }
            Decl::TsTypeAlias(own) => {
                name(&own.id.sym);
                let declared = Declared { value: own.type_ann.as_ref(), at, is_exported };
                self.types.insert(own.id.sym.to_string(), declared);
            }
            Decl::Var(own) => self.variables(own, &at, is_exported),
            _ => {}
        }
    }

    fn variables(&mut self, own: &'m VarDecl, at: &Range<usize>, is_exported: bool) {
        for declarator in &own.decls {
            let Pat::Ident(name) = &declarator.name else { continue };
            self.names.insert(name.sym.to_string());
            if is_exported {
                self.exports.insert(name.sym.to_string(), name.sym.to_string());
            }
            // One of several in a statement does not go out of it alone.
            if let (Some(value), VarDeclKind::Const, 1) = (declarator.init.as_deref(), own.kind, own.decls.len()) {
                let declared = Declared { value, at: at.clone(), is_exported };
                self.consts.insert(name.sym.to_string(), declared);
            }
        }
    }

    /// Whether the file has its own name for something.
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// The local names of what the file imports from the packages that `is_of` takes, with the names they have there.
    pub fn imported(&self, is_of: impl Fn(&str) -> bool) -> impl Iterator<Item = (&str, &str)> {
        let own = self.imports.iter().filter(move |(_, (file, package, _))| file.is_none() && is_of(package));
        own.map(|(local, (_, _, name))| (local.as_str(), name.as_str()))
    }

    /// Whether another file may import `name` from this one.
    pub fn exports(&self, name: &str) -> bool {
        self.exports.values().any(|own| own == name)
    }
}

/// What the name `name` of the file `file` is.
pub fn origin(facts: &[Facts<'_>], file: usize, name: &str) -> Option<Origin> {
    if let Some((from, package, name)) = facts[file].imports.get(name) {
        return match from {
            Some(from) => given(facts, *from, name, STEPS).map(Origin::Own),
            None => Some(Origin::Package(package.clone(), name.clone())),
        };
    }
    let own = Key { file, name: name.to_owned() };
    facts[file].has(name).then_some(Origin::Own(own))
}

/// The declaration of what the file `file` exports as `name`.
pub fn exported_as(facts: &[Facts<'_>], file: usize, name: &str) -> Option<Key> {
    given(facts, file, name, STEPS)
}

/// The same through `steps` files at most.
fn given(facts: &[Facts<'_>], file: usize, name: &str, steps: usize) -> Option<Key> {
    let steps = steps.checked_sub(1)?;
    let own = &facts[file];
    if let Some(local) = own.exports.get(name) {
        return match own.imports.get(local) {
            Some((Some(from), _, name)) => given(facts, *from, name, steps),
            Some((None, ..)) => None,
            None => Some(Key { file, name: local.clone() }),
        };
    }
    if let Some((from, name)) = own.passed.get(name) {
        return given(facts, *from, name, steps);
    }
    own.whole.iter().find_map(|from| given(facts, *from, name, steps))
}
