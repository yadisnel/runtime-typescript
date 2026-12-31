//! The modules that the code of an island loads with `import()`. The text that names one is a mark until the modules have
//! the names that they are served by: first with the file of the program, and then with the module of the browser.

use std::collections::HashMap;

use rtc_swc::ast::{CallExpr, Callee, Expr, Ident, Lit, Module, ModuleItem, Stmt, Str};
use rtc_swc::common::{Span, SyntaxContext};
use rtc_syntax::imports::import_source;
use rtc_syntax::walk::{Visit, walk_expr};
use rtc_syntax::walk_mut::change_expressions;
use rtc_types::ir::Program;

use crate::tree;

/// What a mark begins with: no program names a module so.
const MARK: &str = "@";
/// The name, in the function that takes the object of a module out of what the browser loads, of what it loads.
const LOADED: &str = "loaded";

fn mark(number: usize) -> String {
    format!("{MARK}{number}")
}

/// The number of the mark that `source` is.
fn marked_with(source: &Str) -> Option<usize> {
    source.value.to_string_lossy().strip_prefix(MARK)?.parse().ok()
}

/// `ast`, the module `file` of `program`, with the mark of the file that each `import()` loads.
pub(super) fn marked(program: &Program, file: usize, mut ast: Module) -> Module {
    let Some(module) = program.module(file).filter(|module| !module.loads.is_empty()) else { return ast };
    let loads: HashMap<Span, usize> = module.loads.iter().copied().collect();
    change_expressions(&mut ast, &mut |expr| {
        let Expr::Call(call) = expr else { return };
        let Some((of, span)) = import_source(call).and_then(|src| Some((*loads.get(&src.span)?, src.span))) else {
            return;
        };
        call.args = tree::given(vec![Expr::Lit(Lit::Str(Str { span, ..tree::string(&mark(of)) }))]);
    });
    ast
}

/// The files whose marks are in `stmt`, each with its place.
pub(super) fn of(stmt: &Stmt) -> Vec<(usize, Span)> {
    struct Found(Vec<(usize, Span)>);
    impl<'a> Visit<'a> for Found {
        fn expr(&mut self, expr: &'a Expr) {
            if let Expr::Call(call) = expr
                && let Some(source) = import_source(call)
                && let Some(file) = marked_with(source)
            {
                self.0.push((file, source.span));
            }
            walk_expr(self, expr);
        }
    }
    let mut found = Found(Vec::new());
    found.stmt(stmt);
    found.0
}

/// Changes in `stmts` each `import()` of a marked file into one that gives the object of its module. `place` has, for a
/// file, the module of the browser, the name that the object has there and a name for what the browser loads.
pub(crate) fn linked(
    stmts: Vec<Stmt>,
    place: &mut dyn FnMut(usize) -> Option<(usize, String, SyntaxContext)>,
) -> Vec<Stmt> {
    let mut ast = Module { body: stmts.into_iter().map(ModuleItem::Stmt).collect(), ..Module::default() };
    change_expressions(&mut ast, &mut |expr| {
        let Expr::Call(call) = expr else { return };
        let Some((module, name, ctxt)) = import_source(call).and_then(marked_with).and_then(&mut *place) else {
            return;
        };
        call.args = tree::given(vec![tree::text(&mark(module))]);
        let loaded = Ident { ctxt, ..tree::ident(LOADED) };
        let object = tree::member(Expr::Ident(loaded.clone()), &name);
        let load = std::mem::take(expr);
        *expr = tree::call(tree::member(load, "then"), vec![tree::giving_of(loaded, object)]);
    });
    let stmts = ast.body.into_iter().filter_map(|item| match item {
        ModuleItem::Stmt(stmt) => Some(stmt),
        ModuleItem::ModuleDecl(_) => None,
    });
    stmts.collect()
}

/// Writes in `ast` the name of the module of the browser that each `import()` loads.
pub(crate) fn named(ast: &mut Module, names: &[String]) {
    change_expressions(ast, &mut |expr| {
        let Expr::Call(CallExpr { callee: Callee::Import(_), args, .. }) = expr else { return };
        let Some(source) = args.first_mut() else { return };
        let Expr::Lit(Lit::Str(text)) = &*source.expr else { return };
        if let Some(name) = marked_with(text).and_then(|module| names.get(module)) {
            *source.expr = tree::text(&format!("./{name}"));
        }
    });
}
