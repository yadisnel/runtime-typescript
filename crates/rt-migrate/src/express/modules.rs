//! What each file of an Express project has: its routers, what it does with them, its functions, and where the names
//! that it imports come from.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use rtc_swc::ast::{
    CallExpr, Callee, Decl, DefaultDecl, ExportSpecifier, Expr, ExprOrSpread, FnDecl, ImportSpecifier, Lit, MemberProp,
    Module, ModuleDecl, ModuleExportName, ModuleItem, Pat, Prop, PropOrSpread, Stmt, VarDecl,
};
use rtc_syntax::parse::{Comment, FileKind, parse_file};
use rtc_syntax::walk::{Visit, walk_expr, walk_item, walk_module};

use super::handler::Source;
use super::paths::{placed, resolved};
use crate::File;
use crate::edits::range;

const DEFAULT: &str = "default";
const EXPRESS: &str = "express";

/// A file and its syntax tree.
pub struct Read<'f> {
    pub path: &'f str,
    pub text: &'f str,
    pub ast: Module,
    pub comments: Vec<Comment>,
}

/// Reads a file; nothing when it has a syntax error.
pub fn read(file: &File) -> Option<Read<'_>> {
    let kind =
        if Path::new(&file.path).extension().is_some_and(|end| end == "tsx") { FileKind::Tsx } else { FileKind::Ts };
    let parsed = parse_file(file.text.as_bytes(), kind);
    let ast = parsed.program.filter(|_| parsed.diagnostics.is_empty())?;
    Some(Read { path: &file.path, text: &file.text, ast, comments: parsed.comments })
}

/// Something that a module does with a router: `router.method(…)`, at its top level.
#[derive(Clone)]
pub struct Use<'a> {
    pub router: String,
    pub method: String,
    pub args: Vec<&'a Expr>,
    /// The path that `route(…)` gave before it.
    pub route: Option<&'a Expr>,
    /// Its statement.
    pub at: Range<usize>,
}

/// A function that a module declares.
#[derive(Clone)]
pub struct Named<'a> {
    pub source: Source<'a>,
    /// Its whole declaration.
    pub at: Range<usize>,
}

/// What a module has.
#[derive(Default)]
pub struct Facts<'a> {
    /// Its path in the new project.
    pub place: String,
    /// The routers by their names, with the place of the declaration of each one.
    pub routers: HashMap<String, Range<usize>>,
    /// The names of those that `express()` makes.
    pub apps: Vec<String>,
    pub uses: Vec<Use<'a>>,
    pub functions: HashMap<String, Named<'a>>,
    /// The variables with a value of their own, with their declarations.
    pub constants: HashMap<String, (&'a Expr, Range<usize>)>,
    /// The names of other files, with the module of each one and its name there.
    pub imports: HashMap<String, (usize, String)>,
    /// The names of packages, as `package` or `package.name`.
    pub packages: HashMap<String, String>,
    /// The names that it exports, with their names in it.
    pub exports: HashMap<String, String>,
    /// The specifiers of its imports of other files, with the module of each one.
    pub specifiers: Vec<(Range<usize>, usize)>,
    /// How many times each name is a value in its code.
    pub values: HashMap<String, usize>,
}

/// What each one of `modules` has.
pub fn facts<'a>(modules: &'a [Read<'_>]) -> Vec<Facts<'a>> {
    let places: HashMap<&str, usize> = modules.iter().enumerate().map(|(at, module)| (module.path, at)).collect();
    let find = |module| Finder { module, places: &places, facts: Facts::default() }.found();
    let mut facts: Vec<Facts<'_>> = modules.iter().map(find).collect();
    let has_one_app = facts.iter().filter(|own| !own.apps.is_empty()).count() == 1;
    let mut taken = HashSet::new();
    for (own, module) in facts.iter_mut().zip(modules) {
        let whole = placed(module.path, has_one_app && !own.apps.is_empty());
        let stem = whole.rsplit_once('.').map_or(whole.as_str(), |(stem, _)| stem);
        let others = (2..).map(|count| whole.replacen(stem, &format!("{stem}-{count}"), 1));
        let free = std::iter::once(whole.clone()).chain(others).find(|place| !taken.contains(place));
        own.place = free.unwrap_or_default();
        taken.insert(own.place.clone());
    }
    facts
}

struct Finder<'a, 'p> {
    module: &'a Read<'a>,
    places: &'p HashMap<&'a str, usize>,
    facts: Facts<'a>,
}

fn exported_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}

impl<'a> Finder<'a, '_> {
    fn found(mut self) -> Facts<'a> {
        let module = self.module;
        // The imports go first: they say which names are of Express.
        module.ast.body.iter().for_each(|item| self.import(item));
        module.ast.body.iter().for_each(|item| self.item(item));
        let mut values = Values::default();
        walk_module(&mut values, &module.ast);
        self.facts.values = values.0;
        self.facts
    }

    /// The module that a relative specifier names.
    fn file(&mut self, specifier: &rtc_swc::ast::Str) -> Option<usize> {
        let name = specifier.value.to_string_lossy();
        let is_there = |path: &str| self.places.contains_key(path);
        let path = name.starts_with('.').then(|| resolved(self.module.path, &name, is_there)).flatten()?;
        let file = self.places[path.as_str()];
        self.facts.specifiers.push((range(specifier), file));
        Some(file)
    }

    fn import(&mut self, item: &'a ModuleItem) {
        let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { return };
        let file = self.file(&import.src);
        let package = import.src.value.to_string_lossy().into_owned();
        for specifier in &import.specifiers {
            let (local, name) = match specifier {
                ImportSpecifier::Named(own) => {
                    let name = own.imported.as_ref().map_or_else(|| own.local.sym.to_string(), exported_name);
                    (own.local.sym.to_string(), name)
                }
                ImportSpecifier::Default(own) => (own.local.sym.to_string(), DEFAULT.to_owned()),
                // `import * as express` calls the module, as the default import does.
                ImportSpecifier::Namespace(own) if file.is_none() => (own.local.sym.to_string(), DEFAULT.to_owned()),
                ImportSpecifier::Namespace(_) => continue,
            };
            if let Some(file) = file {
                self.facts.imports.insert(local, (file, name));
            } else {
                let whole = if name == DEFAULT { package.clone() } else { format!("{package}.{name}") };
                self.facts.packages.insert(local, whole);
            }
        }
    }

    fn item(&mut self, item: &'a ModuleItem) {
        let at = range(item);
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt, at),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                for name in self.declaration(&export.decl, at) {
                    self.facts.exports.insert(name.clone(), name);
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                if let Expr::Ident(name) = export.expr.as_ref() {
                    self.facts.exports.insert(DEFAULT.to_owned(), name.sym.to_string());
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                if let DefaultDecl::Fn(function) = &export.decl
                    && let Some(name) = &function.ident
                {
                    self.facts.exports.insert(DEFAULT.to_owned(), name.sym.to_string());
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => {
                if let Some(source) = &export.src {
                    self.file(source);
                    return;
                }
                for specifier in &export.specifiers {
                    if let ExportSpecifier::Named(own) = specifier {
                        let local = exported_name(&own.orig);
                        let name = own.exported.as_ref().map_or_else(|| local.clone(), exported_name);
                        self.facts.exports.insert(name, local);
                    }
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(export)) => {
                self.file(&export.src);
            }
            ModuleItem::ModuleDecl(_) => {}
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt, at: Range<usize>) {
        match stmt {
            Stmt::Decl(decl) => {
                self.declaration(decl, at);
            }
            Stmt::Expr(own) => {
                if let Some(uses) = self.uses(&own.expr, &at) {
                    self.facts.uses.extend(uses);
                }
            }
            _ => {}
        }
    }

    /// Notes what a declaration at the top level gives, and gives its names.
    fn declaration(&mut self, decl: &'a Decl, at: Range<usize>) -> Vec<String> {
        match decl {
            Decl::Fn(FnDecl { ident, function, .. }) => {
                let name = ident.sym.to_string();
                if let Some(source) = Source::declared(function) {
                    self.facts.functions.insert(name.clone(), Named { source, at });
                }
                vec![name]
            }
            Decl::Var(own) => self.variables(own, &at),
            _ => Vec::new(),
        }
    }

    fn variables(&mut self, own: &'a VarDecl, at: &Range<usize>) -> Vec<String> {
        let mut names = Vec::new();
        for declarator in &own.decls {
            let Pat::Ident(name) = &declarator.name else { continue };
            let name = name.sym.to_string();
            names.push(name.clone());
            // With others in its declaration, it cannot be changed alone.
            let ([_], Some(init)) = (own.decls.as_slice(), declarator.init.as_deref()) else { continue };
            if let Some(is_app) = self.is_router(init) {
                self.facts.routers.insert(name.clone(), at.clone());
                self.facts.apps.extend(is_app.then_some(name));
            } else if let Some(source) = Source::of(init) {
                self.facts.functions.insert(name, Named { source, at: at.clone() });
            } else {
                self.facts.constants.insert(name, (init, at.clone()));
            }
        }
        names
    }

    /// Whether `init` makes an application (`true`) or a router (`false`).
    fn is_router(&self, init: &Expr) -> Option<bool> {
        let Expr::Call(CallExpr { callee: Callee::Expr(callee), .. }) = init else { return None };
        match self.facts.package(callee)?.as_str() {
            EXPRESS => Some(true),
            "express.Router" => Some(false),
            _ => None,
        }
    }

    /// What a chain of calls on a router does, in its order.
    fn uses(&self, expr: &'a Expr, at: &Range<usize>) -> Option<Vec<Use<'a>>> {
        let Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) = expr else { return None };
        let Expr::Member(member) = callee.as_ref() else { return None };
        let MemberProp::Ident(method) = &member.prop else { return None };
        let args: Option<Vec<&Expr>> =
            args.iter().map(|ExprOrSpread { spread, expr }| spread.is_none().then_some(expr.as_ref())).collect();
        let (args, method) = (args?, method.sym.to_string());
        if let Expr::Ident(router) = member.obj.as_ref() {
            let router = router.sym.to_string();
            let own = Use { router: router.clone(), method, args, route: None, at: at.clone() };
            // One of another file may be a router: who asks for the uses knows.
            let is_known = self.facts.routers.contains_key(&router) || self.facts.imports.contains_key(&router);
            return is_known.then(|| vec![own]);
        }
        let mut before = self.uses(&member.obj, at)?;
        let last = before.last()?.clone();
        let route = if last.method == "route" { last.args.first().copied() } else { last.route };
        if last.method == "route" {
            before.pop();
        }
        before.push(Use { router: last.router, method, args, route, at: at.clone() });
        Some(before)
    }
}

impl Facts<'_> {
    /// The package that an expression names, as `express.json`.
    pub fn package(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Ident(name) => self.packages.get(&*name.sym).cloned(),
            Expr::Member(member) => {
                let (Expr::Ident(object), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else {
                    return None;
                };
                Some(format!("{}.{}", self.packages.get(&*object.sym)?, name.sym))
            }
            _ => None,
        }
    }
}

/// Where the module that `name` belongs to declares it: the module, and the name there.
pub fn declared(facts: &[Facts<'_>], file: usize, name: &str) -> (usize, String) {
    let Some((from, exported)) = facts[file].imports.get(name) else { return (file, name.to_owned()) };
    let there = facts[*from].exports.get(exported);
    (*from, there.unwrap_or(exported).clone())
}

/// How many times each name is a value.
#[derive(Default)]
struct Values(HashMap<String, usize>);

impl<'a> Visit<'a> for Values {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(name) => *self.0.entry(name.sym.to_string()).or_default() += 1,
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(name) = prop.as_ref()
                    {
                        *self.0.entry(name.sym.to_string()).or_default() += 1;
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn item(&mut self, item: &'a ModuleItem) {
        // A name that a module exports by default is not used by it.
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) = item
            && matches!(export.expr.as_ref(), Expr::Ident(_))
        {
            return;
        }
        walk_item(self, item);
    }
}

/// The places of the texts of a module, which say no name of its code.
#[derive(Default)]
struct Texts(Vec<Range<usize>>);

impl<'a> Visit<'a> for Texts {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Lit(Lit::Str(text)) = expr {
            self.0.push(range(text));
        }
        walk_expr(self, expr);
    }

    fn item(&mut self, item: &'a ModuleItem) {
        let source = match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(own)) => Some(&own.src),
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(own)) => own.src.as_ref(),
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(own)) => Some(&own.src),
            _ => None,
        };
        self.0.extend(source.map(|source| range(source.as_ref())));
        walk_item(self, item);
    }
}

/// How many times the code of a module says each name.
pub fn words(text: &str, ast: &Module, comments: &[Comment]) -> HashMap<String, usize> {
    let mut texts = Texts::default();
    walk_module(&mut texts, ast);
    let offset = |at: u32| usize::try_from(at).unwrap_or(usize::MAX);
    texts.0.extend(comments.iter().map(|comment| offset(comment.start)..offset(comment.end)));
    texts.0.sort_unstable_by_key(|at| at.start);
    let mut out = HashMap::new();
    let mut start = 0;
    let end = text.len()..text.len();
    for at in texts.0.into_iter().chain(std::iter::once(end)) {
        for word in super::handler::words(text.get(start..at.start).unwrap_or_default()) {
            *out.entry(word.to_owned()).or_default() += 1;
        }
        start = start.max(at.end);
    }
    out
}
