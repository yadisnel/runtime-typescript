//! What works only in the browser, outside the code of an island: the server renders a page once and writes
//! no handler, so that code would never run.

use rtc_swc::ast::{
    ArrowFunctionBody, Callee, Class, Decl, DefaultDecl, Expr, Function, Ident, JSXAttrOrSpread, JSXElement,
    JSXElementName, ModuleDecl, ModuleItem, Pat, Stmt,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_class, walk_expr, walk_item, walk_jsx, walk_stmt};
use rtc_types::ir::Program;
use rtc_types::jsx::attribute_name;
use rtc_types::jsx_calls::html_tag;
use rtc_types::jsx_html::{Written, written};

use crate::emit::Problem;
use crate::link::Live;
use crate::names;

/// The code of the error.
pub const CLIENT_ONLY: &str = "ui::client-only";
/// The code of the error of an `import()` that a server would run.
pub const DYNAMIC_IMPORT: &str = "strict::dynamic-import";
/// The modules of `rt:ui`.
const UI: &str = "rt:ui";
/// What does nothing on the server.
const FUNCTIONS: [&str; 3] = ["effect", "onMount", "Portal"];

/// The uses in the file `file` of what only the browser runs, in declarations that no island reaches. `live` is what
/// the browser gets.
pub(crate) fn misplaced(program: &Program, file: usize, live: &Live) -> Vec<Problem> {
    let Some(module) = program.module(file) else { return Vec::new() };
    let mut finder = Finder { program, file, problems: Vec::new() };
    let mut loads = Loads { file, is_live: false, runs: Runs::AtOnce, problems: Vec::new() };
    for item in &module.ast.body {
        loads.is_live = is_live(item, file, live);
        loads.item(item);
        if !loads.is_live {
            finder.item(item);
        }
    }
    finder.problems.append(&mut loads.problems);
    finder.problems
}

/// Whether an island reaches what `item` declares, or its module when it declares nothing.
fn is_live(item: &ModuleItem, file: usize, live: &Live) -> bool {
    let declared = declared(item);
    if declared.is_empty() {
        return live.files.contains(&file);
    }
    declared.iter().any(|name| live.names.contains(&(file, name.span)))
}

fn declared(item: &ModuleItem) -> Vec<Ident> {
    let of = |decl: &Decl| {
        let mut out = Vec::new();
        names::of_decl(decl, &mut out);
        out
    };
    match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => of(decl),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => of(&export.decl),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
            DefaultDecl::Fn(function) => function.ident.iter().cloned().collect(),
            DefaultDecl::Class(class) => class.ident.iter().cloned().collect(),
            DefaultDecl::TsInterfaceDecl(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

struct Finder<'p> {
    program: &'p Program,
    file: usize,
    problems: Vec<Problem>,
}

impl Finder<'_> {
    /// Reports `name` when it is one of the functions of `rt:ui` that only the browser runs.
    fn name(&mut self, name: &Ident) {
        let Some(symbol) = self.program.symbol_of(self.file, name) else { return };
        let symbol = &self.program.symbols[self.program.target_of(symbol)];
        let is_ui = self.program.module(symbol.file).is_some_and(|module| module.name.starts_with(UI));
        if is_ui && FUNCTIONS.contains(&symbol.name.as_str()) {
            self.report(name.span, &format!("`{}`", symbol.name));
        }
    }

    fn report(&mut self, span: Span, what: &str) {
        let message = format!("{what} works only in the browser, and no island has this code");
        self.problems.push(Problem { file: self.file, span, code: CLIENT_ONLY, message });
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn item(&mut self, item: &'a ModuleItem) {
        // An import uses nothing yet.
        if !matches!(item, ModuleItem::ModuleDecl(ModuleDecl::Import(_))) {
            walk_item(self, item);
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Ident(name) = expr {
            self.name(name);
        }
        walk_expr(self, expr);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if let JSXElementName::Ident(name) = &element.opening.name {
            self.name(name);
        }
        if html_tag(&element.opening.name).is_some() {
            for attr in &element.opening.attrs {
                let JSXAttrOrSpread::JSXAttr(attr) = attr else { continue };
                let name = attribute_name(&attr.name).0;
                if written(&name) == Written::Handler {
                    self.report(attr.name.span(), &format!("The handler `{name}`"));
                }
            }
        }
        walk_jsx(self, element);
    }
}

/// When the code that is being read runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Runs {
    /// With its module, or when the server makes an object or a page.
    AtOnce,
    /// When something calls the function that has it.
    WhenCalled,
}

/// Finds the calls of `import()` that a server would run.
struct Loads {
    file: usize,
    /// Whether an island has the declaration.
    is_live: bool,
    runs: Runs,
    problems: Vec<Problem>,
}

impl Loads {
    fn while_it(&mut self, runs: Runs, read: impl FnOnce(&mut Self)) {
        let around = std::mem::replace(&mut self.runs, runs);
        read(self);
        self.runs = around;
    }

    /// A function with these parameters: the one of a component runs on the server too.
    fn called<'a>(&mut self, params: impl Iterator<Item = &'a Pat>, is_component: bool, body: impl FnOnce(&mut Self)) {
        self.while_it(Runs::AtOnce, |loads| params.for_each(|param| loads.pat(param)));
        self.while_it(if is_component { Runs::AtOnce } else { Runs::WhenCalled }, body);
    }
}

impl<'a> Visit<'a> for Loads {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Arrow(arrow) => match &*arrow.body {
                ArrowFunctionBody::Expr(value) => {
                    self.called(arrow.params.iter(), is_element(value), |loads| loads.expr(value));
                }
                ArrowFunctionBody::FunctionBody(body) => {
                    let is_component = gives_element(&body.stmts);
                    self.called(arrow.params.iter(), is_component, |loads| loads.statements(&body.stmts));
                }
            },
            Expr::Call(call) if matches!(call.callee, Callee::Import(_)) => {
                let why = match (self.is_live, self.runs) {
                    (true, Runs::WhenCalled) => return walk_expr(self, expr),
                    (true, Runs::AtOnce) => {
                        "the server runs this code too: call it in a handler, in `onMount` or in `effect`"
                    }
                    (false, _) => "no island has this code",
                };
                let message = format!("`import()` works only in the browser, and {why}");
                self.problems.push(Problem { file: self.file, span: call.span, code: DYNAMIC_IMPORT, message });
            }
            _ => walk_expr(self, expr),
        }
    }

    fn function(&mut self, function: &'a Function) {
        let stmts = function.body.as_ref().map_or(&[][..], |body| &body.stmts);
        let params = function.params.iter().map(|param| &param.pat);
        self.called(params, gives_element(stmts), |loads| loads.statements(stmts));
    }

    fn class(&mut self, class: &'a Class) {
        self.while_it(Runs::AtOnce, |loads| walk_class(loads, class));
    }
}

/// Whether the function with the statements `stmts` returns an element that it writes.
fn gives_element(stmts: &[Stmt]) -> bool {
    struct Found(bool);
    impl<'a> Visit<'a> for Found {
        fn stmt(&mut self, stmt: &'a Stmt) {
            if let Stmt::Return(ret) = stmt {
                self.0 |= ret.arg.as_deref().is_some_and(is_element);
            }
            walk_stmt(self, stmt);
        }
        // What is inside is of other functions.
        fn expr(&mut self, _expr: &'a Expr) {}
        fn function(&mut self, _function: &'a Function) {}
        fn class(&mut self, _class: &'a Class) {}
    }
    let mut found = Found(false);
    found.statements(stmts);
    found.0
}

/// Whether `expr` may be an element that is written in it.
fn is_element(expr: &Expr) -> bool {
    match expr {
        Expr::JSXElement(_) | Expr::JSXFragment(_) => true,
        Expr::Paren(paren) => is_element(&paren.expr),
        Expr::Cond(cond) => is_element(&cond.cons) || is_element(&cond.alt),
        Expr::Bin(binary) => is_element(&binary.right),
        _ => false,
    }
}
