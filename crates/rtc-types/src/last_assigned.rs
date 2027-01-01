//! Where each variable of a module is assigned last. What a condition told of a variable holds in a function made after
//! that place, and a `const` stands for the condition it holds only while nothing assigns the variables it reads.

use std::collections::HashMap;

use rtc_swc::ast::{
    AssignTarget, Decl, ExportSpecifier, Expr, ForHead, Function, Module, ModuleDecl, ModuleExportName, ModuleItem,
    ParamOrTsParamProp, Pat, SimpleAssignTarget, Stmt, TsParamPropParam, VarDecl, VarDeclKind, VarDeclOrExpr,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::flow::{assigned_by, assigned_by_target, without_assertions};
use crate::patterns::pattern_names;
use crate::walk::{Visit, walk_constructor, walk_expr, walk_function, walk_module, walk_stmt};

/// The place of an assignment that may run at any time.
const ANY_TIME: BytePos = BytePos(u32::MAX);

impl Checker {
    /// Records where `module` assigns last each of its variables.
    pub(crate) fn record_last_assigned(&mut self, module: &Module) {
        let file = self.file;
        let found = last_assigned(module).into_iter().map(|(declared, at)| ((file, declared), at));
        self.declared.last_assigned.extend(found);
    }

    /// Where the variable `symbol` is assigned last after its declaration, if it is.
    pub(crate) fn last_assigned(&self, symbol: usize) -> Option<BytePos> {
        let symbol = &self.symbols[symbol];
        self.declared.last_assigned.get(&(symbol.file, symbol.decl.lo)).copied()
    }
}

/// Where each `let`, parameter and `catch` binding of `module` is assigned last, by the place of its name. An assignment
/// inside a statement that begins after the declaration counts at the end of that statement, and one inside a function
/// that does not declare the variable, at any time. What a module exports another one may read at any time.
fn last_assigned(module: &Module) -> HashMap<BytePos, BytePos> {
    let mut walk = Walk::default();
    let mut names = Names::new();
    for item in &module.body {
        match item {
            ModuleItem::Stmt(stmt) => add_statement(&mut names, stmt),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                add_declaration(&mut names, &export.decl);
                if let Decl::Var(var) = &export.decl {
                    walk.any_time(var);
                }
            }
            ModuleItem::ModuleDecl(_) => {}
        }
    }
    walk.within(names, |walk| {
        walk_module(walk, module);
        for item in &module.body {
            let ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) = item else { continue };
            for specifier in export.specifiers.iter().filter(|_| export.src.is_none()) {
                if let ExportSpecifier::Named(named) = specifier
                    && let ModuleExportName::Ident(name) = &named.orig
                {
                    walk.assigned(&name.sym, ANY_TIME);
                }
            }
        }
    });
    walk.last
}

/// The names a scope declares, each with its place if it is of a variable that can be assigned.
type Names = HashMap<String, Option<BytePos>>;

struct Scope {
    names: Names,
    /// How many functions are around it.
    functions: usize,
}

#[derive(Default)]
struct Walk {
    scopes: Vec<Scope>,
    functions: usize,
    /// The statements around, the innermost last.
    statements: Vec<Span>,
    last: HashMap<BytePos, BytePos>,
}

impl Walk {
    fn within(&mut self, names: Names, walk: impl FnOnce(&mut Self)) {
        self.scopes.push(Scope { names, functions: self.functions });
        walk(self);
        self.scopes.pop();
    }

    fn in_function(&mut self, parameters: Names, walk: impl FnOnce(&mut Self)) {
        self.functions += 1;
        self.within(parameters, walk);
        self.functions -= 1;
    }

    /// Records that `name` is assigned at `at`.
    fn assigned(&mut self, name: &str, at: BytePos) {
        let Some(scope) = self.scopes.iter().rev().find(|scope| scope.names.contains_key(name)) else { return };
        let Some(declared) = scope.names[name] else { return };
        let at = if scope.functions == self.functions {
            let around = self.statements.iter().rev().filter(|statement| statement.lo > declared);
            around.fold(at, |at, statement| at.max(statement.hi))
        } else {
            ANY_TIME
        };
        let last = self.last.entry(declared).or_insert(at);
        *last = (*last).max(at);
    }

    fn all_assigned(&mut self, names: &[String], at: BytePos) {
        for name in names {
            self.assigned(name, at);
        }
    }

    /// Says that the variables of `var` may be assigned at any time: what a module exports, and every `var`.
    fn any_time(&mut self, var: &VarDecl) {
        if var.kind != VarDeclKind::Const {
            self.last.extend(names_of(var).into_iter().map(|(_, span)| (span.lo, ANY_TIME)));
        }
    }

    /// The parts of a `try`, whose `catch` has its binding in a scope of its own.
    fn attempt(&mut self, attempt: &rtc_swc::ast::TryStmt) {
        self.statements(&attempt.block.stmts);
        if let Some(handler) = &attempt.handler {
            let mut names = Names::new();
            handler.param.iter().for_each(|param| add_pattern(&mut names, param));
            self.within(names, |walk| {
                handler.param.iter().for_each(|param| walk.pat(param));
                walk.statements(&handler.body.stmts);
            });
        }
        if let Some(finalizer) = &attempt.finalizer {
            self.statements(&finalizer.stmts);
        }
    }

    /// The children of a statement, in the scope it opens.
    fn inside(&mut self, stmt: &Stmt) {
        let mut names = Names::new();
        match stmt {
            Stmt::Try(attempt) => return self.attempt(attempt),
            Stmt::Switch(switch) => {
                switch.cases.iter().flat_map(|case| &case.cons).for_each(|stmt| add_statement(&mut names, stmt));
            }
            Stmt::For(looping) => {
                if let Some(VarDeclOrExpr::VarDecl(var)) = &looping.init {
                    add_variables(&mut names, var);
                }
            }
            Stmt::ForOf(looping) => add_head(&mut names, &looping.left),
            Stmt::ForIn(looping) => add_head(&mut names, &looping.left),
            _ => {}
        }
        self.within(names, |walk| walk_stmt(walk, stmt));
    }
}

fn names_of(var: &VarDecl) -> Vec<(String, Span)> {
    let mut names = Vec::new();
    var.decls.iter().for_each(|declarator| pattern_names(&declarator.name, &mut names));
    names
}

fn add_variables(names: &mut Names, var: &VarDecl) {
    let place = |span: Span| (var.kind != VarDeclKind::Const).then_some(span.lo);
    names.extend(names_of(var).into_iter().map(|(name, span)| (name, place(span))));
}

fn add_pattern(names: &mut Names, pat: &Pat) {
    let mut found = Vec::new();
    pattern_names(pat, &mut found);
    names.extend(found.into_iter().map(|(name, span)| (name, Some(span.lo))));
}

fn add_head(names: &mut Names, head: &ForHead) {
    if let ForHead::VarDecl(var) = head {
        add_variables(names, var);
    }
}

fn add_statement(names: &mut Names, stmt: &Stmt) {
    if let Stmt::Decl(decl) = stmt {
        add_declaration(names, decl);
    }
}

fn add_declaration(names: &mut Names, decl: &Decl) {
    let constant = match decl {
        Decl::Var(var) => return add_variables(names, var),
        Decl::Fn(function) => &function.ident,
        Decl::Class(class) => &class.ident,
        Decl::TsEnum(declared) => &declared.id,
        _ => return,
    };
    names.insert(constant.sym.to_string(), None);
}

/// `expr` without the parentheses and the assertions around it.
pub(crate) fn bare(expr: &Expr) -> &Expr {
    match without_assertions(expr) {
        Expr::TsAs(asserted) => bare(&asserted.expr),
        Expr::TsSatisfies(checked) => bare(&checked.expr),
        other => other,
    }
}

/// The expression that an assignment gives a value.
pub(crate) fn target(left: &AssignTarget) -> Option<&Expr> {
    match left {
        AssignTarget::Simple(SimpleAssignTarget::Paren(target)) => Some(&target.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsNonNull(target)) => Some(&target.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsAs(target)) => Some(&target.expr),
        _ => None,
    }
}

impl<'a> Visit<'a> for Walk {
    fn statements(&mut self, stmts: &'a [Stmt]) {
        let mut names = Names::new();
        for stmt in stmts {
            add_statement(&mut names, stmt);
        }
        self.within(names, |walk| {
            for stmt in stmts {
                walk.stmt(stmt);
            }
        });
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        if matches!(stmt, Stmt::Block(_) | Stmt::Labeled(_) | Stmt::Return(_) | Stmt::Throw(_)) {
            return walk_stmt(self, stmt);
        }
        self.statements.push(stmt.span());
        if let Stmt::ForOf(rtc_swc::ast::ForOfStmt { left: ForHead::Pat(pat), .. })
        | Stmt::ForIn(rtc_swc::ast::ForInStmt { left: ForHead::Pat(pat), .. }) = stmt
        {
            let mut names = Vec::new();
            assigned_by(pat, &mut names);
            self.all_assigned(&names, stmt.span().lo);
        }
        self.inside(stmt);
        self.statements.pop();
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl
            && var.kind == VarDeclKind::Var
        {
            self.any_time(var);
        }
        crate::walk::walk_decl(self, decl);
    }

    fn function(&mut self, function: &'a Function) {
        let mut names = Names::new();
        function.params.iter().for_each(|param| add_pattern(&mut names, &param.pat));
        self.in_function(names, |walk| walk_function(walk, function));
    }

    fn constructor(&mut self, constructor: &'a rtc_swc::ast::Constructor) {
        let mut names = Names::new();
        for param in &constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => add_pattern(&mut names, &param.pat),
                ParamOrTsParamProp::TsParamProp(property) => match &property.param {
                    TsParamPropParam::Ident(binding) => {
                        names.insert(binding.id.sym.to_string(), Some(binding.id.span.lo));
                    }
                    TsParamPropParam::Assign(assign) => add_pattern(&mut names, &assign.left),
                },
            }
        }
        self.in_function(names, |walk| walk_constructor(walk, constructor));
    }

    fn expr(&mut self, expr: &'a Expr) {
        let at = expr.span().lo;
        match expr {
            Expr::Arrow(arrow) => {
                let mut names = Names::new();
                arrow.params.iter().for_each(|param| add_pattern(&mut names, param));
                return self.in_function(names, |walk| walk_expr(walk, expr));
            }
            Expr::Assign(assign) => match &assign.left {
                AssignTarget::Simple(SimpleAssignTarget::Ident(binding)) => self.assigned(&binding.id.sym, at),
                AssignTarget::Pat(pattern) => {
                    let mut names = Vec::new();
                    assigned_by_target(pattern, &mut names);
                    self.all_assigned(&names, at);
                }
                left @ AssignTarget::Simple(_) => {
                    if let Some(Expr::Ident(name)) = target(left).map(bare) {
                        self.assigned(&name.sym, at);
                    }
                }
            },
            Expr::Update(update) => {
                if let Expr::Ident(name) = bare(&update.arg) {
                    self.assigned(&name.sym, at);
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

#[cfg(test)]
mod tests {
    use rtc_syntax::parse::{FileKind, parse_whole};

    use super::*;
    use crate::binder::offset;

    /// The text after the place where `text` assigns last the variable declared at `name`.
    fn after<'t>(text: &'t str, name: &str) -> Option<&'t str> {
        let module = parse_whole(text, FileKind::Ts).expect("a module");
        let declared = text.find(name).expect("the declaration");
        let (_, at) = last_assigned(&module).into_iter().find(|(place, _)| offset(*place) as usize == declared)?;
        Some(if at == ANY_TIME { "at any time" } else { &text[offset(at) as usize..] })
    }

    #[test]
    fn a_variable_that_nothing_assigns() {
        assert_eq!(after("let a = 1; { let a = 2; a = 3; }", "a = 1"), None);
        assert_eq!(after("let a = 1; for (let a = 0; a < 3; a++) {}", "a = 1"), None);
        assert_eq!(after("let a = 1; try {} catch (a) { a = 2; }", "a = 1"), None);
    }

    #[test]
    fn an_assignment_counts_at_the_end_of_its_statement() {
        assert_eq!(after("let a = 1; if (b) { a = 2; } end();", "a = 1"), Some(" end();"));
        assert_eq!(after("let a = 1; try { a = 2; } catch (a) {} end();", "a = 1"), Some(" end();"));
        assert_eq!(after("let a = 1; for (a of b) {} end();", "a = 1"), Some(" end();"));
        assert_eq!(after("let a = 1; [a] = b; end();", "a = 1"), Some(" end();"));
        assert_eq!(after("let a = 1; (a as number) = 2; end();", "a = 1"), Some(" end();"));
    }

    #[test]
    fn an_assignment_inside_a_function_may_run_at_any_time() {
        assert_eq!(after("let a = 1; const f = () => { { const a = 1; } a = 2; };", "a = 1"), Some("at any time"));
        assert_eq!(after("function f(a) { return () => { a++; }; }", "a)"), Some("at any time"));
        assert_eq!(after("class C { static { let a = 1; a = 2; end(); } }", "a = 1"), Some(" end(); } }"));
    }

    #[test]
    fn what_a_module_exports_may_change_at_any_time() {
        assert_eq!(after("export let a = 1;", "a = 1"), Some("at any time"));
        assert_eq!(after("let a = 1; export { a };", "a = 1"), Some("at any time"));
        assert_eq!(after("const a = 1; export { a };", "a = 1"), None);
    }
}
