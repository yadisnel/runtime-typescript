//! Statements: declarations, loops, `switch`, and the jumps out of them.

use rtc_analysis::model::Node;
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{
    ClassDecl, ClassExpr, Decl, Expr, FnDecl, ForStmt, Ident, IfStmt, Pat, Stmt, SwitchStmt, UsingDecl, VarDecl,
    VarDeclKind, VarDeclOrExpr,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::ir::SymbolId;

use crate::captures::names;
use crate::context::{FunctionCx, Lower, Target};
use crate::coverage::Kind;
use crate::destructure::Mode;
use crate::disposal::Waits;
use crate::exceptions::Exit;
use crate::exprs::bare;
use crate::functions::Source;

impl FunctionCx<'_, '_> {
    /// The statements of a block, whose functions exist from its start.
    pub fn block(&mut self, stmts: &[Stmt]) -> Lower<()> {
        self.open_block(stmts)?;
        for stmt in stmts {
            if let Stmt::Decl(Decl::Fn(function)) = stmt {
                self.function_declaration(function)?;
            }
        }
        let waits = self.waits_of(stmts.iter());
        self.in_order(stmts, waits)
    }

    /// The statements `stmts` of a block; what follows a `using` runs before it disposes of its value.
    fn in_order(&mut self, stmts: &[Stmt], waits: Option<Waits>) -> Lower<()> {
        for (at, stmt) in stmts.iter().enumerate() {
            if let Stmt::Decl(Decl::Using(using)) = stmt {
                return self.using(using, waits, &|f, waits| f.in_order(&stmts[at + 1..], waits));
            }
            self.stmt(stmt)?;
        }
        Ok(())
    }

    fn function_declaration(&mut self, function: &FnDecl) -> Lower<()> {
        // An overload has no code: the function that implements it follows.
        let Some(source) = Source::function(&function.function) else { return Ok(()) };
        let model = self.cx.shared.model;
        let id = model.function_at(Node::new(self.cx.file, source.span));
        let symbol = id.and_then(|id| model.function_symbol(self.cx.file, &function.ident, id));
        let Some(symbol) = symbol else { return self.fail(function.ident.span, "this function") };
        // What a function that nothing uses calls may have no code either.
        let is_live = id.is_some_and(|id| self.cx.shared.analysis.live.functions.contains(&id));
        if !is_live || !self.is_local(symbol) {
            return Ok(());
        }
        if self.cx.generic_function(symbol).is_some() {
            let kept = self.generic_closures(symbol, &source)?;
            return self.define(symbol, kept, function.ident.span);
        }
        let ty = self.cx.program().symbols[symbol].ty;
        let value = self.closure(&format!("{}.{}", self.name, function.ident.sym), &source, ty)?;
        self.define(symbol, value, function.ident.span)
    }

    fn class_declaration(&mut self, class: &ClassDecl) -> Lower<()> {
        let symbol = self.cx.declared(&class.ident)?;
        let Some(id) = self.cx.shared.model.class_of(symbol) else {
            return self.fail(class.ident.span, "a class declared in a function");
        };
        self.define_class(id, Some(symbol), class.class.span).map(|_| ())
    }

    /// A class expression, held by the binding `symbol` when it is what declares it.
    pub fn class_expr(&mut self, class: &ClassExpr, symbol: Option<SymbolId>) -> Lower<Value> {
        let span = class.class.span;
        let node = class.ident.as_ref().map_or(span, |ident| ident.span);
        let Some(id) = self.cx.shared.class_at.get(&(self.cx.file, node)).copied() else {
            return self.fail(span, "this class");
        };
        let of = self.define_class(id, symbol, span)?;
        if symbol.is_some() { Ok(self.undefined()) } else { self.constructor_value(of, span) }
    }

    pub fn stmt(&mut self, stmt: &Stmt) -> Lower<()> {
        self.at(stmt.span(), |f| {
            // A declaration of variables counts itself, also the one of an `export`.
            if !matches!(stmt, Stmt::Decl(_)) {
                f.covered(Kind::Code, stmt.span());
            }
            f.stmt_here(stmt)
        })
    }

    fn stmt_here(&mut self, stmt: &Stmt) -> Lower<()> {
        let labels = std::mem::take(&mut self.labels);
        match stmt {
            Stmt::Empty(_) => Ok(()),
            Stmt::Expr(stmt) if self.append_to_string(&stmt.expr)? => Ok(()),
            Stmt::Expr(stmt) => self.expr(&stmt.expr).map(|_| ()),
            Stmt::Block(block) if labels.is_empty() => self.block(&block.stmts),
            Stmt::Decl(decl) => self.declaration(decl),
            Stmt::Return(stmt) => {
                let value = match &stmt.arg {
                    Some(arg) => self.expr(arg)?,
                    None => return self.return_nothing(stmt.span),
                };
                self.return_value(value, stmt.span)
            }
            Stmt::If(stmt) => self.if_else(stmt),
            Stmt::Labeled(stmt) => {
                self.labels = labels;
                self.labels.push(stmt.label.sym.to_string());
                self.stmt(&stmt.body)
            }
            Stmt::Break(stmt) => self.leave(stmt.span, stmt.label.as_ref(), false),
            Stmt::Continue(stmt) => self.leave(stmt.span, stmt.label.as_ref(), true),
            Stmt::While(stmt) => self.building(stmt.span, |f| f.while_loop(labels, &stmt.test, &stmt.body)),
            Stmt::DoWhile(stmt) => self.building(stmt.span, |f| f.do_while(labels, &stmt.test, &stmt.body)),
            Stmt::For(stmt) => self.for_loop(labels, stmt),
            Stmt::ForOf(stmt) => self.for_of(labels, stmt),
            Stmt::Switch(stmt) => self.switch(labels, stmt),
            Stmt::Throw(stmt) => self.throw(&stmt.arg),
            Stmt::Try(stmt) if labels.is_empty() => self.try_statement(stmt),
            Stmt::Debugger(_) => {
                if !self.cx.shared.options.release {
                    self.body.effect(Op::Breakpoint);
                }
                Ok(())
            }
            // Any other statement a label names: only a `break` can leave it.
            stmt if !labels.is_empty() => {
                let next = self.body.block();
                self.within(Target { labels, break_to: next, continue_to: None, plain: false }, |f| f.stmt(stmt))?;
                self.body.jump(next);
                self.body.go_to(next);
                Ok(())
            }
            _ => self.fail(stmt.span(), "this kind of statement"),
        }
    }

    fn if_else(&mut self, stmt: &IfStmt) -> Lower<()> {
        let (then, otherwise, next) = (self.body.block(), self.body.block(), self.body.block());
        self.condition(&stmt.test, then, otherwise)?;
        self.body.go_to(then);
        self.stmt(&stmt.cons)?;
        self.body.jump(next);
        self.body.go_to(otherwise);
        match &stmt.alt {
            Some(alt) => self.stmt(alt)?,
            None => self.covered(Kind::Otherwise, stmt.span),
        }
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Lowers what is inside a statement that jumps can name.
    fn within(&mut self, target: Target, lower: impl FnOnce(&mut Self) -> Lower<()>) -> Lower<()> {
        self.targets.push(target);
        let out = lower(self);
        self.targets.pop();
        out
    }

    /// `break` or `continue`, with or without a label.
    fn leave(&mut self, span: Span, label: Option<&Ident>, continues: bool) -> Lower<()> {
        let named = |target: &&Target| match label {
            Some(label) => target.labels.iter().any(|l| **l == *label.sym),
            None if continues => target.continue_to.is_some(),
            None => target.plain,
        };
        let position = self.targets.iter().rposition(|target| named(&target));
        let block =
            position.map(|at| &self.targets[at]).and_then(|t| if continues { t.continue_to } else { Some(t.break_to) });
        let (Some(target), Some(block)) = (position, block) else {
            return self.fail(span, "a jump without its target");
        };
        self.leave_by(Exit::Jump { block, target }, None)
    }

    /// The body of a loop, which `break` leaves to `exit` and `continue` to `next`.
    pub fn loop_body(&mut self, labels: Vec<String>, body: &Stmt, next: BlockId, exit: BlockId) -> Lower<()> {
        let target = Target { labels, break_to: exit, continue_to: Some(next), plain: true };
        self.within(target, |f| f.stmt(body))?;
        self.body.jump(next);
        Ok(())
    }

    fn while_loop(&mut self, labels: Vec<String>, test: &Expr, body: &Stmt) -> Lower<()> {
        let (head, inside, exit) = (self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        self.condition(test, inside, exit)?;
        self.body.go_to(inside);
        self.loop_body(labels, body, head, exit)?;
        self.body.go_to(exit);
        Ok(())
    }

    fn do_while(&mut self, labels: Vec<String>, test: &Expr, body: &Stmt) -> Lower<()> {
        let (inside, check, exit) = (self.body.block(), self.body.block(), self.body.block());
        self.body.jump(inside);
        self.body.go_to(inside);
        self.loop_body(labels, body, check, exit)?;
        self.body.go_to(check);
        self.condition(test, inside, exit)?;
        self.body.go_to(exit);
        Ok(())
    }

    fn for_loop(&mut self, labels: Vec<String>, stmt: &ForStmt) -> Lower<()> {
        let mut declared = Vec::new();
        match &stmt.init {
            Some(VarDeclOrExpr::VarDecl(decl)) => {
                for ident in decl.decls.iter().flat_map(|d| names(&d.name)) {
                    declared.push((self.open(ident)?, ident.span));
                }
                self.variables(decl)?;
            }
            Some(VarDeclOrExpr::UsingDecl(using)) => return self.for_using(&labels, stmt, using),
            Some(VarDeclOrExpr::Expr(expr)) => {
                self.expr(expr)?;
            }
            None => {}
        }
        self.building(stmt.span, |f| f.repeat(labels, stmt, declared))
    }

    /// A `for (using name = value; …; …)`, whose end disposes of the value, once.
    fn for_using(&mut self, labels: &[String], stmt: &ForStmt, using: &UsingDecl) -> Lower<()> {
        for ident in using.decls.iter().flat_map(|d| names(&d.name)) {
            self.open(ident)?;
        }
        let waits = using.is_await.then(|| self.waits());
        self.using(using, waits, &|f, _| f.building(stmt.span, |f| f.repeat(labels.to_vec(), stmt, Vec::new())))
    }

    /// The part of a `for` that runs more than once; `declared` are the variables each step has anew.
    fn repeat(&mut self, labels: Vec<String>, stmt: &ForStmt, declared: Vec<(SymbolId, Span)>) -> Lower<()> {
        let (head, inside, update, exit) = (self.body.block(), self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        match &stmt.test {
            Some(test) => self.condition(test, inside, exit)?,
            None => self.body.jump(inside),
        }
        self.body.go_to(inside);
        self.loop_body(labels, &stmt.body, update, exit)?;
        self.body.go_to(update);
        for (symbol, span) in declared {
            self.renew(symbol, span)?;
        }
        if let Some(update) = &stmt.update {
            self.expr(update)?;
        }
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    /// A `switch`: its tests in order, then the code of its cases, each one going on to the next.
    fn switch(&mut self, labels: Vec<String>, stmt: &SwitchStmt) -> Lower<()> {
        let value = self.expr(&stmt.discriminant)?;
        let exit = self.body.block();
        let blocks: Vec<BlockId> = stmt.cases.iter().map(|_| self.body.block()).collect();
        let mut default = exit;
        for (case, &block) in stmt.cases.iter().zip(&blocks) {
            let Some(test) = &case.test else {
                default = block;
                continue;
            };
            let test_value = self.expr(bare(test))?;
            let equal = self.strict_equal(value, test_value, test.span())?;
            let next = self.body.block();
            self.body.branch(equal, block, next);
            self.body.go_to(next);
        }
        if default == exit {
            self.covered(Kind::Otherwise, stmt.span);
        }
        self.body.jump(default);
        let target = Target { labels, break_to: exit, continue_to: None, plain: true };
        self.within(target, |f| {
            for case in &stmt.cases {
                f.open_block(&case.cons)?;
            }
            for (position, case) in stmt.cases.iter().enumerate() {
                f.body.go_to(blocks[position]);
                f.covered(Kind::Code, case.span);
                case.cons.iter().try_for_each(|stmt| f.stmt(stmt))?;
                f.body.jump(blocks.get(position + 1).copied().unwrap_or(exit));
            }
            Ok(())
        })?;
        self.body.go_to(exit);
        Ok(())
    }

    fn declaration(&mut self, decl: &Decl) -> Lower<()> {
        match decl {
            Decl::Var(vars) => self.variables(vars),
            // A function was created at the start of its block, a type has no code, and the members of an enum are
            // constants where they are read.
            Decl::Class(class) => self.class_declaration(class),
            Decl::Fn(_) | Decl::TsInterface(_) | Decl::TsTypeAlias(_) => Ok(()),
            // A namespace that is only declared holds types.
            Decl::TsModule(namespace) if namespace.declare => Ok(()),
            _ => self.fail(decl.span(), "this kind of declaration"),
        }
    }

    fn variables(&mut self, vars: &VarDecl) -> Lower<()> {
        self.covered(Kind::Code, vars.span);
        for declarator in &vars.decls {
            if self.cx.is_unused(&declarator.name) {
                continue;
            }
            if let (Some(Expr::Class(class)), Pat::Ident(name)) =
                (declarator.init.as_deref().map(bare), &declarator.name)
                && let Some(symbol) =
                    Some(self.cx.declared(&name.id)?).filter(|s| self.cx.shared.model.class_of(*s).is_some())
            {
                self.class_expr(class, Some(symbol))?;
                continue;
            }
            if let (Some(init), Pat::Ident(name)) = (&declarator.init, &declarator.name)
                && let Some(symbol) =
                    Some(self.cx.declared(&name.id)?).filter(|s| self.cx.generic_function(*s).is_some())
            {
                self.define_generic(symbol, init)?;
                continue;
            }
            if let Some(init) = &declarator.init {
                let value = self.at(declarator.span, |f| f.initial(vars.kind, declarator, init))?;
                let ty = self.taken_type(init)?;
                self.bind_to(&declarator.name, (value, init), ty, Mode::Declare)?;
                if vars.kind == VarDeclKind::Const {
                    self.keep_class(&declarator.name, value)?;
                }
                continue;
            }
            for ident in names(&declarator.name) {
                let symbol = self.cx.declared(ident)?;
                let ty = self.cx.symbol_type(symbol, ident.span)?;
                // Without `undefined` in its type, its first assignment gives it a value, and the checker refuses a
                // read before.
                if self.cx.members(&ty).contains(&Type::Undefined) {
                    let value = self.undefined();
                    self.define(symbol, value, ident.span)?;
                }
            }
        }
        Ok(())
    }
}
