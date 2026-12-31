//! The calls of `import("…")`, which only the code of an island may have. Their type is the promise of the object of what
//! the module exports. The program of the server has the islands too, and there a function that loads a module only throws:
//! nobody calls it, and what it does with the module needs no code. The module runs in no server.

use std::collections::HashMap;

use rtc_swc::ast::{
    ArrowFunctionBody, CallExpr, Callee, Class, Expr, Function, FunctionBody, Module, ReturnStmt, Stmt,
};
use rtc_swc::common::Span;
use rtc_syntax::imports::{import_calls, import_source};
use rtc_syntax::walk::{Visit, walk_expr};
use rtc_syntax::walk_mut::{Change, change_module, change_within};

use crate::binder::Checker;
use crate::intern::{TypeId, well_known};
use crate::ir::{ModuleIr, Program};
use crate::jsx_calls::ELEMENTS;
use crate::jsx_tree::Tree;
use crate::links::Links;

/// The function of [`ELEMENTS`] that throws, and its name in the code that calls it, which no program writes.
const ABSENT: &str = "absent";
const CALLED: &str = "@absent";

impl Checker {
    /// The type of a call of `import()`.
    pub(crate) fn import_call(&mut self, call: &CallExpr) -> TypeId {
        // `import("./m")` names a module of the program (TS2307).
        let source = import_source(call);
        let module = source.and_then(|source| self.resolve_source(source));
        for arg in &call.args {
            self.check_in_context(&arg.expr);
        }
        if let (Some(source), Some(_)) = (source, module) {
            self.absent_call(call.span, &source.value.to_string_lossy());
        }
        let object = module.map_or(well_known::ERROR, |module| self.namespace_type(module));
        self.library_instance("Promise", vec![object])
    }

    /// Makes what the server does in place of the call at `span`, which loads `path`. A program without the module of the
    /// function has no islands.
    fn absent_call(&mut self, span: Span, path: &str) {
        let Some(module) = self.modules.iter().position(|module| module.name == ELEMENTS) else { return };
        let Some(symbol) = self.exported(module, ABSENT, 0).and_then(|found| found.value) else { return };
        let mut tree = Tree::new(span.lo);
        let (callee, path) = (tree.name(CALLED), tree.text(path));
        let made = tree.call(callee, vec![path], None);
        self.push_scope();
        self.name_symbol(CALLED, symbol);
        self.check_expr(&made, None);
        self.pop_scope();
        self.needs(module);
        self.declared.elements.calls.insert((self.file, span), made);
    }
}

/// The files that the module `file` loads with `import()`, each with the place of the text that names it.
pub(crate) fn loaded(links: &Links, file: usize, ast: &Module) -> Vec<(Span, usize)> {
    let sources = import_calls(ast).into_iter().filter_map(import_source);
    sources.filter_map(|src| Some((src.span, links.target(file, &src.value.to_string_lossy())?))).collect()
}

/// Makes each function that loads a module one that only throws.
pub(crate) fn change(program: &mut Program, modules: &mut [ModuleIr]) {
    if modules.iter().all(|module| module.loads.is_empty()) {
        return;
    }
    let mut elements = std::mem::take(&mut program.elements);
    let calls: HashMap<(usize, Span), Expr> =
        elements.iter().filter(|(_, made)| is_absent(made)).map(|(at, made)| (*at, made.clone())).collect();
    for module in modules {
        change_module(&mut module.ast, &mut Server { calls: &calls, file: module.file });
    }
    for ((file, _), made) in &mut elements {
        change_within(made, &mut Server { calls: &calls, file: *file });
    }
    program.elements = elements;
}

fn is_absent(made: &Expr) -> bool {
    matches!(made, Expr::Call(CallExpr { callee: Callee::Expr(callee), .. })
        if matches!(&**callee, Expr::Ident(name) if &*name.sym == CALLED))
}

struct Server<'c> {
    calls: &'c HashMap<(usize, Span), Expr>,
    file: usize,
}

impl Server<'_> {
    /// What the function with `body` does in place of it, when it loads a module.
    fn instead(&self, body: Body<'_>) -> Option<Expr> {
        self.calls.get(&(self.file, load_in(body)?)).cloned()
    }

    fn statements_instead(&self, body: &FunctionBody) -> Option<Vec<Stmt>> {
        let made = self.instead(Body::Statements(&body.stmts))?;
        Some(vec![Stmt::Return(ReturnStmt { span: body.span, arg: Some(Box::new(made)) })])
    }
}

impl Change for Server<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        let Expr::Arrow(arrow) = expr else { return };
        match &mut *arrow.body {
            ArrowFunctionBody::Expr(value) => {
                if let Some(made) = self.instead(Body::Value(value)) {
                    **value = made;
                }
            }
            ArrowFunctionBody::FunctionBody(body) => {
                if let Some(stmts) = self.statements_instead(body) {
                    body.stmts = stmts;
                }
            }
        }
    }

    fn function(&mut self, function: &mut Function) {
        if let Some(body) = &mut function.body
            && let Some(stmts) = self.statements_instead(body)
        {
            body.stmts = stmts;
        }
    }
}

/// The body of a function.
#[derive(Clone, Copy)]
enum Body<'a> {
    Statements(&'a [Stmt]),
    Value(&'a Expr),
}

/// The place of the first call of `import()` in a body, without the functions and the classes inside.
fn load_in(body: Body<'_>) -> Option<Span> {
    struct Found(Option<Span>);
    impl<'a> Visit<'a> for Found {
        fn expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::Arrow(_) => {}
                Expr::Call(call) if matches!(call.callee, Callee::Import(_)) => {
                    self.0.get_or_insert(call.span);
                }
                _ => walk_expr(self, expr),
            }
        }
        fn function(&mut self, _function: &'a Function) {}
        fn class(&mut self, _class: &'a Class) {}
    }
    let mut found = Found(None);
    match body {
        Body::Statements(stmts) => found.statements(stmts),
        Body::Value(value) => found.expr(value),
    }
    found.0
}
