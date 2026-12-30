//! What works only in the browser, outside the code of an island (042 FR-008): the server renders a page once and writes
//! no handler, so that code would never run.

use rtc_swc::ast::{
    Decl, DefaultDecl, Expr, Ident, JSXAttrOrSpread, JSXElement, JSXElementName, ModuleDecl, ModuleItem, Stmt,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_item, walk_jsx};
use rtc_types::ir::Program;
use rtc_types::jsx::attribute_name;
use rtc_types::jsx_calls::html_tag;
use rtc_types::jsx_html::{Written, written};

use crate::emit::Problem;
use crate::link::Live;
use crate::names;

/// The code of the error.
pub const CLIENT_ONLY: &str = "ui::client-only";
/// The modules of `rt:ui`.
const UI: &str = "rt:ui";
/// What does nothing on the server.
const FUNCTIONS: [&str; 3] = ["effect", "onMount", "Portal"];

/// The uses in the file `file` of what only the browser runs, in declarations that no island reaches. `live` is what
/// the browser gets.
pub(crate) fn misplaced(program: &Program, file: usize, live: &Live) -> Vec<Problem> {
    let Some(module) = program.module(file) else { return Vec::new() };
    let mut finder = Finder { program, file, problems: Vec::new() };
    for item in &module.ast.body {
        if !is_live(item, file, live) {
            finder.item(item);
        }
    }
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
