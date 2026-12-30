//! The constructs of other frameworks that `specs/016-diagnostics/contracts/habits.md` names (016 FR-011).

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use rtc_diag::Code;
use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, CallExpr, Callee, Decl, ExportSpecifier, Expr, Function, ImportDecl, ImportSpecifier,
    JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName, Lit, MemberExpr, MemberProp, Module,
    ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt, TsKeywordTypeKind, TsType, VarDeclarator,
};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_function, walk_item, walk_jsx, walk_module, walk_pat};

use crate::rewrites::range;

/// A construct of another framework in a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Habit {
    /// Which one.
    pub code: Code,
    /// Where it is.
    pub at: Range<u32>,
}

impl Habit {
    /// What the diagnostic says.
    #[must_use]
    pub fn message(&self) -> &'static str {
        match self.code {
            Code::HabitReactUseState => "React hooks do not exist in rt; use a signal",
            Code::HabitReactUseEffect => "React hooks do not exist in rt; use `effect` or `onMount`",
            Code::HabitReactUseContext => "React hooks do not exist in rt; use the contexts of `rt:ui`",
            Code::HabitReactHook => "React hooks do not exist in rt; a component runs once and reads signals",
            Code::HabitReactEventHandler => "a component outside an island sends no event handlers to the browser",
            Code::HabitNextLink => "`next/link` does not exist in rt; use `Link` of `rt:ui`",
            Code::HabitNextNavigation => "the navigation of Next.js does not exist in rt; use the one of `rt:ui`",
            Code::HabitNextImport => "Next.js does not exist in rt; use `rt:http` and `rt:ui`",
            Code::HabitRemixImport => "Remix does not exist in rt; use `rt:http` and `rt:ui`",
            Code::HabitNextDataFetching => {
                "rt does not call this function of Next.js; a page reads its data in `loader`"
            }
            Code::HabitNextUseClient => "rt has no `\"use client\"`; use `island`",
            Code::HabitNextUseServer => "rt has no `\"use server\"`; use `action` or `query`",
            Code::HabitNextUseCache => "rt has no `\"use cache\"`; use `cached`",
            Code::HabitExpressApp => "Express does not exist in rt; use `router` and `serve`",
            Code::HabitExpressHandler => "a handler of rt takes `ctx` and returns a `Response`",
            Code::HabitNodeProcessEnv => "`process` does not exist in rt; use `env` of `rt:config`",
            Code::HabitNodeFs => "the `fs` of Node does not exist in rt; use `rt:fs`",
            Code::HabitNodeBuffer => "`Buffer` does not exist in rt; use `Bytes`",
            Code::HabitPrismaClient => "Prisma does not exist in rt; use `sql`",
            Code::HabitDrizzleQuery => "Drizzle does not exist in rt; use `sql`",
            Code::HabitKnexQuery => "Knex does not exist in rt; use `sql`",
            Code::HabitZodSchema => "rt validates against a type, not a schema; use `validate`",
            Code::HabitFetchAny => "the body of a response needs a type; use `validate`",
            other => other.summary(),
        }
    }
}

/// What a module has of other frameworks.
#[derive(Debug, Default)]
pub struct Habits {
    /// The constructs, in the order of the file.
    pub found: Vec<Habit>,
    /// The places whose other errors the constructs explain: the specifiers of their imports, the names of Node's
    /// globals, the `any` of a response and the names of the event handlers.
    pub explained: Vec<Range<u32>>,
}

/// The habits of a module.
#[must_use]
pub fn habits(module: &Module) -> Habits {
    let mut names = Names::default();
    walk_module(&mut names, module);
    let Names { imports, declared, reads_react, islands } = names;
    let mut finder = Finder {
        imports,
        declared,
        events: reads_react.filter(|_| !islands),
        open: Vec::new(),
        out: Habits::default(),
    };
    finder.directives(module.body.iter().map_while(|item| match item {
        ModuleItem::Stmt(stmt) => Some(stmt),
        ModuleItem::ModuleDecl(_) => None,
    }));
    walk_module(&mut finder, module);
    let mut out = finder.out;
    out.found.sort_by_key(|habit| habit.at.start);
    out
}

/// What a name of the module is in the module it comes from.
#[derive(Clone, Debug)]
struct Imported {
    from: String,
    /// The name it is exported with; none for the whole module, whose members are what it exports.
    name: Option<String>,
    specifier: Range<u32>,
}

/// The first walk: what the module imports and what it declares.
#[derive(Default)]
struct Names {
    imports: HashMap<String, Imported>,
    declared: HashSet<String>,
    /// The specifier of the import of React.
    reads_react: Option<Range<u32>>,
    /// Whether it imports `island`.
    islands: bool,
}

const DEFAULT: &str = "default";
const REACT: &str = "react";
const RESPONSE_METHODS: [&str; 7] = ["json", "send", "status", "sendStatus", "render", "end", "redirect"];
const DATA_EXPORTS: [&str; 3] = ["getServerSideProps", "getStaticProps", "getStaticPaths"];

impl Names {
    fn import(&mut self, import: &ImportDecl) {
        let from = import.src.value.to_string_lossy().into_owned();
        let specifier = range(&import.src);
        if from == REACT {
            self.reads_react = Some(specifier.clone());
        }
        for listed in &import.specifiers {
            let (local, name) = match listed {
                ImportSpecifier::Default(default) => (&default.local, Some(DEFAULT.to_owned())),
                ImportSpecifier::Namespace(namespace) => (&namespace.local, None),
                ImportSpecifier::Named(named) => {
                    let name = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), exported_name);
                    self.islands |= from == "rt:ui" && name == "island";
                    (&named.local, Some(name))
                }
            };
            let imported = Imported { from: from.clone(), name, specifier: specifier.clone() };
            self.imports.insert(local.sym.to_string(), imported);
        }
    }
}

impl<'a> Visit<'a> for Names {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item {
            self.import(import);
        }
        walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Class(class) => _ = self.declared.insert(class.ident.sym.to_string()),
            Decl::Fn(function) => _ = self.declared.insert(function.ident.sym.to_string()),
            _ => {}
        }
        walk_decl(self, decl);
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Ident(name) = pat {
            self.declared.insert(name.id.sym.to_string());
        }
        walk_pat(self, pat);
    }
}

/// The second walk, which finds the constructs.
struct Finder {
    imports: HashMap<String, Imported>,
    declared: HashSet<String>,
    /// The specifier of React, in a module whose event handlers are React's.
    events: Option<Range<u32>>,
    /// The constructs around the place of the walk: one inside another of its code is part of it.
    open: Vec<Code>,
    out: Habits,
}

impl Finder {
    fn add(&mut self, code: Code, at: Range<u32>) {
        self.out.found.push(Habit { code, at });
    }

    /// The import that a name of the module is, unless the module declares the name again.
    fn import(&self, name: &str) -> Option<&Imported> {
        self.imports.get(name).filter(|_| !self.declared.contains(name))
    }

    /// The import an expression reads and the name it has there: a name, or a member of a whole module.
    fn read(&self, expr: &Expr) -> Option<(Imported, String)> {
        match expr {
            Expr::Ident(name) => {
                let import = self.import(&name.sym)?;
                Some((import.clone(), import.name.clone()?))
            }
            Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(member), .. }) => {
                let Expr::Ident(whole) = obj.as_ref() else { return None };
                let import = self.import(&whole.sym)?;
                let is_whole = import.name.as_deref().is_none_or(|name| name == DEFAULT);
                is_whole.then(|| (import.clone(), member.sym.to_string()))
            }
            _ => None,
        }
    }

    /// Whether an expression is a global of Node that the module does not declare or import.
    fn is_global(&self, expr: &Expr, global: &str) -> bool {
        matches!(expr, Expr::Ident(name) if &*name.sym == global)
            && !self.declared.contains(global)
            && !self.imports.contains_key(global)
    }

    /// The code of a call, with the specifier of what it calls.
    fn call(&self, call: &CallExpr) -> Option<(Code, Range<u32>)> {
        let Callee::Expr(callee) = &call.callee else { return None };
        if let Some((import, name)) = self.read(callee)
            && let Some(code) = called(&import.from, &name)
        {
            return Some((code, import.specifier));
        }
        let Expr::Ident(root) = chain_root(callee) else { return None };
        let import = self.import(&root.sym)?;
        let is_schema =
            is_module(&import.from, "zod") && import.name.as_deref().is_none_or(|n| n == "z" || n == DEFAULT);
        is_schema.then(|| (Code::HabitZodSchema, import.specifier.clone()))
    }

    /// The code an expression gives, where, and the place it explains.
    fn construct(&self, expr: &Expr) -> Option<(Code, Range<u32>, Range<u32>)> {
        match expr {
            Expr::Call(call) => self.call(call).map(|(code, explained)| (code, range(call), explained)),
            Expr::New(new) => {
                let (import, name) = self.read(&new.callee)?;
                (name == "PrismaClient").then(|| (Code::HabitPrismaClient, range(new), import.specifier))
            }
            Expr::Member(member) if is_named(&member.prop, "env") => {
                let imported = self.read(&member.obj).filter(|(import, name)| {
                    name == DEFAULT && matches!(import.from.as_str(), "process" | "node:process")
                });
                let explained = match imported {
                    Some((import, _)) => import.specifier,
                    None if self.is_global(&member.obj, "process") => range(&member.obj),
                    None => return None,
                };
                Some((Code::HabitNodeProcessEnv, range(member), explained))
            }
            Expr::Ident(_) if self.is_global(expr, "Buffer") => Some((Code::HabitNodeBuffer, range(expr), range(expr))),
            Expr::TsAs(cast) if is_any(&cast.type_ann) && is_response_body(&cast.expr) => {
                Some((Code::HabitFetchAny, range(&cast.type_ann), range(&cast.type_ann)))
            }
            _ => None,
        }
    }

    /// The constructs that are an import.
    fn imported(&mut self, import: &ImportDecl) {
        let from = import.src.value.to_string_lossy();
        let brings_buffer = import.specifiers.iter().any(|listed| {
            matches!(listed, ImportSpecifier::Named(named)
                if named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), exported_name) == "Buffer")
        });
        let code = match &*from {
            "next/link" => Code::HabitNextLink,
            "next/navigation" | "next/router" => Code::HabitNextNavigation,
            "fs" | "fs/promises" | "node:fs" | "node:fs/promises" => Code::HabitNodeFs,
            "buffer" | "node:buffer" if brings_buffer => Code::HabitNodeBuffer,
            _ if is_module(&from, "next") => Code::HabitNextImport,
            _ if from.starts_with("@remix-run/") => Code::HabitRemixImport,
            _ => return,
        };
        self.add(code, range(import));
        self.out.explained.push(range(&import.src));
    }

    /// The functions Next.js reads the data of a page with.
    fn exported(&mut self, item: &ModuleItem) {
        let ModuleItem::ModuleDecl(decl) = item else { return };
        let mut found: Vec<(String, Range<u32>)> = Vec::new();
        match decl {
            ModuleDecl::ExportDecl(export) => match &export.decl {
                Decl::Fn(function) => found.push((function.ident.sym.to_string(), range(&function.ident))),
                Decl::Var(var) => found.extend(var.decls.iter().filter_map(|one| match &one.name {
                    Pat::Ident(name) => Some((name.id.sym.to_string(), range(&name.id))),
                    _ => None,
                })),
                _ => {}
            },
            ModuleDecl::ExportNamed(export) => {
                found.extend(export.specifiers.iter().filter_map(|listed| match listed {
                    ExportSpecifier::Named(named) => {
                        let name = named.exported.as_ref().unwrap_or(&named.orig);
                        Some((exported_name(name), range(name)))
                    }
                    _ => None,
                }));
            }
            _ => {}
        }
        found.retain(|(name, _)| DATA_EXPORTS.contains(&name.as_str()));
        for (_, at) in found {
            self.add(Code::HabitNextDataFetching, at);
        }
    }

    /// The directives a list of statements begins with.
    fn directives<'a>(&mut self, stmts: impl Iterator<Item = &'a Stmt>) {
        for stmt in stmts {
            let Stmt::Expr(alone) = stmt else { break };
            let Expr::Lit(Lit::Str(text)) = alone.expr.as_ref() else { break };
            let code = match &*text.value.to_string_lossy() {
                "use client" => Code::HabitNextUseClient,
                "use server" => Code::HabitNextUseServer,
                text if text == "use cache" || text.starts_with("use cache: ") => Code::HabitNextUseCache,
                _ => continue,
            };
            self.add(code, range(text));
        }
    }

    /// A handler of Express: `(req, res)` whose body answers through the second parameter.
    fn handler(&mut self, params: &[&Pat], walk: impl FnOnce(&mut Answers<'_>)) {
        let [Pat::Ident(request), Pat::Ident(response), ..] = params else { return };
        let names = (request.id.sym.trim_start_matches('_'), &*response.id.sym);
        if !matches!(names, ("req", "res") | ("request", "response")) {
            return;
        }
        let mut answers = Answers { response: names.1, found: false };
        walk(&mut answers);
        if !answers.found {
            return;
        }
        self.add(Code::HabitExpressHandler, range(params[0]).start..range(params[1]).end);
        let express = self.imports.values().find(|import| import.from == "express");
        self.out.explained.extend(express.map(|import| import.specifier.clone()));
    }
}

impl<'a> Visit<'a> for Finder {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item {
            self.imported(import);
        }
        self.exported(item);
        walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            for at in var.decls.iter().filter_map(loose_body) {
                self.add(Code::HabitFetchAny, at.clone());
                self.out.explained.push(at);
            }
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Arrow(arrow) = expr {
            self.arrow(arrow);
        }
        let Some((code, at, explained)) = self.construct(expr) else { return walk_expr(self, expr) };
        self.out.explained.push(explained);
        if self.open.contains(&code) {
            return walk_expr(self, expr);
        }
        self.add(code, at);
        self.open.push(code);
        walk_expr(self, expr);
        self.open.pop();
    }

    fn function(&mut self, function: &'a Function) {
        if let Some(body) = &function.body {
            self.directives(body.stmts.iter());
            let params: Vec<&Pat> = function.params.iter().map(|param| &param.pat).collect();
            self.handler(&params, |answers| body.stmts.iter().for_each(|stmt| answers.stmt(stmt)));
        }
        walk_function(self, function);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        let opening = &element.opening;
        let is_html = matches!(&opening.name, JSXElementName::Ident(tag) if tag.sym.starts_with(|c: char| c.is_ascii_lowercase()));
        if let (true, Some(react)) = (is_html, self.events.clone()) {
            for (attribute, name) in opening.attrs.iter().filter_map(event_handler) {
                self.add(Code::HabitReactEventHandler, attribute);
                self.out.explained.extend([react.clone(), name]);
            }
        }
        walk_jsx(self, element);
    }
}

impl Finder {
    fn arrow(&mut self, arrow: &ArrowExpr) {
        let params: Vec<&Pat> = arrow.params.iter().collect();
        match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(body) => {
                self.directives(body.stmts.iter());
                self.handler(&params, |answers| body.stmts.iter().for_each(|stmt| answers.stmt(stmt)));
            }
            ArrowFunctionBody::Expr(body) => self.handler(&params, |answers| answers.expr(body)),
        }
    }
}

/// Whether a body calls a method of a response on the parameter `response`.
struct Answers<'n> {
    response: &'n str,
    found: bool,
}

impl<'a> Visit<'a> for Answers<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr
            && let Callee::Expr(callee) = &call.callee
            && let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(method), .. }) = callee.as_ref()
            && RESPONSE_METHODS.contains(&&*method.sym)
            && matches!(chain_root(obj), Expr::Ident(root) if &*root.sym == self.response)
        {
            self.found = true;
        }
        walk_expr(self, expr);
    }
}

/// The code of a call of what `from` exports as `name`.
fn called(from: &str, name: &str) -> Option<Code> {
    Some(match (from, name) {
        (REACT, "useState") => Code::HabitReactUseState,
        (REACT, "useEffect" | "useLayoutEffect") => Code::HabitReactUseEffect,
        (REACT, "useContext") => Code::HabitReactUseContext,
        (REACT, _) if is_hook(name) => Code::HabitReactHook,
        ("express", DEFAULT | "Router") => Code::HabitExpressApp,
        ("knex", DEFAULT | "knex") => Code::HabitKnexQuery,
        _ if is_module(from, "drizzle-orm") => Code::HabitDrizzleQuery,
        _ => return None,
    })
}

/// Whether a name is one of a hook: `use` and a capital.
fn is_hook(name: &str) -> bool {
    name.strip_prefix("use").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// Whether a specifier is a package or one of its paths.
fn is_module(from: &str, package: &str) -> bool {
    from.strip_prefix(package).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Where a chain of calls and members starts: `z` in `z.string().min(1)`.
fn chain_root(expr: &Expr) -> &Expr {
    match expr {
        Expr::Member(member) => chain_root(&member.obj),
        Expr::Call(CallExpr { callee: Callee::Expr(callee), .. }) => chain_root(callee),
        other => other,
    }
}

fn is_named(prop: &MemberProp, name: &str) -> bool {
    matches!(prop, MemberProp::Ident(prop) if &*prop.sym == name)
}

fn is_any(ty: &TsType) -> bool {
    matches!(ty, TsType::TsKeywordType(keyword) if keyword.kind == TsKeywordTypeKind::TsAnyKeyword)
}

/// Whether an expression is the body of a response: `response.json()`, awaited or not.
fn is_response_body(expr: &Expr) -> bool {
    match expr {
        Expr::Await(wait) => is_response_body(&wait.arg),
        Expr::Paren(paren) => is_response_body(&paren.expr),
        Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) => {
            args.is_empty() && matches!(callee.as_ref(), Expr::Member(member) if is_named(&member.prop, "json"))
        }
        _ => false,
    }
}

/// The `any` of `const data: any = await response.json()`.
fn loose_body(declarator: &VarDeclarator) -> Option<Range<u32>> {
    let Pat::Ident(name) = &declarator.name else { return None };
    let ty = &name.type_ann.as_ref()?.type_ann;
    (is_any(ty) && is_response_body(declarator.init.as_ref()?)).then(|| range(ty))
}

/// The place of an attribute that is an event handler of React, and the one of its name.
fn event_handler(attribute: &JSXAttrOrSpread) -> Option<(Range<u32>, Range<u32>)> {
    let JSXAttrOrSpread::JSXAttr(attribute) = attribute else { return None };
    let JSXAttrName::Ident(name) = &attribute.name else { return None };
    let is_event = name.sym.strip_prefix("on").is_some_and(|event| event.starts_with(|c: char| c.is_ascii_uppercase()));
    (is_event && matches!(attribute.value, Some(JSXAttrValue::JSXExprContainer(_))))
        .then(|| (range(attribute), range(name)))
}

fn exported_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}
