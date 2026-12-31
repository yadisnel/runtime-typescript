//! What the names of a file of Next.js are: those that it imports from a package or from another file, and the directive
//! at its start.

use std::collections::HashMap;
use std::ops::Range;

use rtc_swc::ast::{
    Expr, ImportSpecifier, Lit, MemberProp, Module, ModuleDecl, ModuleExportName, ModuleItem, Stmt, TsEntityName,
};

use super::values::is_framework;
use crate::edits::range;
use crate::place::{asset, resolved};

/// Where all the code of a file runs, as its first line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Directive {
    /// `"use client"`.
    Client,
    /// `"use server"`.
    Server,
}

/// The start of the specifiers that name a file from the folder of the sources.
pub struct Alias {
    pub prefix: &'static str,
    /// That folder, or those where it may be, with a `/` at the end.
    pub roots: &'static [&'static str],
}

impl Alias {
    /// The file that `specifier` names from the file at `from`.
    pub fn found(&self, from: &str, specifier: &str, is_there: impl Fn(&str) -> bool) -> Option<String> {
        if specifier.starts_with('.') {
            return resolved(from, specifier, is_there);
        }
        let own = specifier.strip_prefix(self.prefix)?;
        self.roots.iter().find_map(|root| resolved(root, own, &is_there))
    }

    /// The file without code that `specifier` names from the file at `from`.
    fn asset(&self, from: &str, specifier: &str) -> Option<String> {
        if specifier.starts_with('.') {
            return asset(from, specifier);
        }
        let root = self.roots.iter().find(|root| from.starts_with(**root))?;
        asset(root, specifier.strip_prefix(self.prefix)?)
    }
}

/// How a framework arranges its routes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// The App Router of Next.js, where a file says that its components run in the browser. In the others those with a
    /// state or with handlers do.
    #[default]
    App,
    /// The Pages Router of Next.js.
    Pages,
    Remix,
}

/// What tells the conversion of a framework from that of the others.
pub struct Framework {
    pub alias: Alias,
    pub style: Style,
}

/// The names of a file.
#[derive(Debug, Default)]
pub struct Names {
    pub directive: Option<Directive>,
    pub style: Style,
    /// Those of a package, as `next/link` for what it exports by default and as `react.useState`.
    packages: HashMap<String, String>,
    /// Those of other files, with the place of each file.
    pub files: HashMap<String, usize>,
    /// The specifiers of its imports of other files, with the place of each file.
    pub specifiers: Vec<(Range<usize>, usize)>,
    /// The specifiers of the files without code that it imports, with the path of each one.
    pub assets: Vec<(Range<usize>, String)>,
    /// The names of those files, with the text before the specifier.
    pub sheets: HashMap<String, Range<usize>>,
}

/// The directive of a module, and the place of its statement.
pub fn directive(ast: &Module) -> Option<(Directive, Range<usize>)> {
    let ModuleItem::Stmt(Stmt::Expr(own)) = ast.body.first()? else { return None };
    let Expr::Lit(Lit::Str(text)) = own.expr.as_ref() else { return None };
    let directive = match &*text.value.to_string_lossy() {
        "use client" => Directive::Client,
        "use server" => Directive::Server,
        _ => return None,
    };
    Some((directive, range(own)))
}

fn imported(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}

/// The name of the package and of what it exports, when it is not its default.
fn whole(package: &str, name: Option<&str>) -> String {
    name.filter(|name| *name != "default").map_or_else(|| package.to_owned(), |name| format!("{package}.{name}"))
}

impl Names {
    /// Those of the file at `path`, among the `places` of all.
    pub fn of(path: &str, ast: &Module, places: &HashMap<&str, usize>, framework: &Framework) -> Self {
        let Framework { alias, style } = framework;
        let directive = directive(ast).map(|(directive, _)| directive);
        let mut names = Self { directive, style: *style, ..Self::default() };
        for item in &ast.body {
            let source = match item {
                ModuleItem::ModuleDecl(ModuleDecl::Import(own)) => own.src.as_ref(),
                ModuleItem::ModuleDecl(ModuleDecl::ExportAll(own)) => own.src.as_ref(),
                ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(own)) => match &own.src {
                    Some(source) => source.as_ref(),
                    None => continue,
                },
                _ => continue,
            };
            let package = source.value.to_string_lossy();
            // What the framework does with a file goes after its name.
            let package = package.split_once('?').map_or(&*package, |(package, _)| package);
            let file = alias.found(path, package, |path| places.contains_key(path)).map(|path| places[path.as_str()]);
            names.specifiers.extend(file.map(|file| (range(source), file)));
            if file.is_none() {
                names.assets.extend(alias.asset(path, package).map(|path| (range(source), path)));
            }
            let ModuleItem::ModuleDecl(ModuleDecl::Import(own)) = item else { continue };
            for specifier in &own.specifiers {
                names.import(specifier, package, file);
                if let ImportSpecifier::Default(name) = specifier {
                    names.sheets.insert(name.local.sym.to_string(), range(own).start..range(source).start);
                }
            }
        }
        names
    }

    fn import(&mut self, specifier: &ImportSpecifier, package: &str, file: Option<usize>) {
        let (local, name) = match specifier {
            ImportSpecifier::Named(own) => {
                let name = own.imported.as_ref().map_or_else(|| own.local.sym.to_string(), imported);
                (own.local.sym.to_string(), Some(name))
            }
            ImportSpecifier::Default(own) => (own.local.sym.to_string(), None),
            ImportSpecifier::Namespace(own) => (own.local.sym.to_string(), None),
        };
        match file {
            Some(file) => {
                self.files.insert(local, file);
            }
            None => {
                self.packages.insert(local, whole(package, name.as_deref()));
            }
        }
    }

    /// The names of other files and of packages that are not of the framework.
    pub fn own(&self) -> impl Iterator<Item = &str> {
        let packages = self.packages.iter().filter(|(_, name)| !is_framework(name)).map(|(local, _)| local);
        self.files.keys().chain(packages).map(String::as_str)
    }

    /// What the name `local` is in its package.
    pub fn package(&self, local: &str) -> Option<&str> {
        self.packages.get(local).map(String::as_str)
    }

    /// What an expression names in a package, as `react.useState`.
    pub fn of_expr(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Ident(name) => self.package(&name.sym).map(str::to_owned),
            Expr::Member(member) => {
                let (Expr::Ident(object), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else {
                    return None;
                };
                Some(whole(self.package(&object.sym)?, Some(&name.sym)))
            }
            _ => None,
        }
    }

    /// What the name of a type is, as `react.ReactNode`. One that is not of a package is as the program writes it.
    pub fn of_type(&self, name: &TsEntityName) -> String {
        match name {
            TsEntityName::Ident(name) => self.package(&name.sym).map_or_else(|| name.sym.to_string(), str::to_owned),
            TsEntityName::TsQualifiedName(own) => format!("{}.{}", self.of_type(&own.left), own.right.sym),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Alias;

    const ALIAS: Alias = Alias { prefix: "@/", roots: &["src/", ""] };

    #[test]
    fn an_alias_is_the_folder_of_the_sources() {
        let there = |path: &str| ["src/lib/db.ts", "ui/button.tsx"].contains(&path);
        assert_eq!(ALIAS.found("src/app/page.tsx", "@/lib/db", there).as_deref(), Some("src/lib/db.ts"));
        assert_eq!(ALIAS.found("app/page.tsx", "@/ui/button", there).as_deref(), Some("ui/button.tsx"));
        assert_eq!(ALIAS.found("app/page.tsx", "../ui/button", there).as_deref(), Some("ui/button.tsx"));
        assert_eq!(ALIAS.found("app/page.tsx", "react", there), None);
    }
}
