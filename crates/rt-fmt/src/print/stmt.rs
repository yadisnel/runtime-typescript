//! Statements.

use rtc_swc::ast::{
    BlockStmt, Decl, Expr, ForHead, ForStmt, FunctionBody, Ident, IfStmt, Pat, Stmt, SwitchCase, SwitchStmt, TryStmt,
    VarDeclKind, VarDeclOrExpr, VarDeclarator,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat, group, indent};
use crate::print::Printer;
use crate::print::list::Items;
use crate::print::pat::pat_end;
use crate::source::{at, end, start};

/// Statements or members, each on its line.
pub fn lines(list: Items<'_>) -> Doc<'_> {
    let mut parts = Vec::new();
    for item in list.items {
        if !parts.is_empty() {
            parts.push(if item.blank { Doc::Blank } else { Doc::Hard });
        }
        parts.extend([item.doc, item.trail]);
    }
    for (comment, blank) in list.dangling {
        if !parts.is_empty() {
            parts.push(if blank { Doc::Blank } else { Doc::Hard });
        }
        parts.push(comment);
    }
    cat(parts)
}

/// Lines between braces.
pub fn braced(inner: Doc<'_>) -> Doc<'_> {
    if inner.is_nil() {
        return Doc::Text("{}");
    }
    cat(vec![Doc::Text("{"), indent(cat(vec![Doc::Hard, inner])), Doc::Hard, Doc::Text("}")])
}

impl<'a> Printer<'a> {
    pub fn stmts(&mut self, stmts: &'a [Stmt], close: usize) -> Doc<'a> {
        let kept = stmts.iter().filter(|s| !matches!(s, Stmt::Empty(_)));
        lines(self.items(kept, close, |s| (start(s), end(s)), Self::stmt))
    }

    pub fn block(&mut self, block: &'a BlockStmt) -> Doc<'a> {
        let lead = self.lead(at(block.span.lo));
        cat(vec![lead, braced(self.stmts(&block.stmts, at(block.span.hi) - 1))])
    }

    /// The body of a function after its signature.
    pub fn function_body(&mut self, body: &'a FunctionBody) -> Doc<'a> {
        let lead = self.lead(at(body.span.lo));
        cat(vec![Doc::Text(" "), lead, braced(self.stmts(&body.stmts, at(body.span.hi) - 1))])
    }

    /// The statement that a condition or a loop runs, after its head.
    fn clause(&mut self, stmt: &'a Stmt) -> Doc<'a> {
        match stmt {
            Stmt::Empty(_) => Doc::Text(";"),
            Stmt::Block(block) => cat(vec![Doc::Text(" "), self.block(block)]),
            other => {
                let lead = self.lead(start(other));
                group(indent(cat(vec![Doc::Line, lead, self.stmt(other)])))
            }
        }
    }

    pub fn stmt(&mut self, stmt: &'a Stmt) -> Doc<'a> {
        match stmt {
            Stmt::Block(block) => self.block(block),
            Stmt::Empty(_) => Doc::Text(";"),
            Stmt::Debugger(_) => Doc::Text("debugger;"),
            Stmt::With(with) => {
                let close = self.source.token(end(with.obj.as_ref()));
                let head = self.condition(&with.obj, close);
                cat(vec![Doc::Text("with "), head, self.clause(&with.body)])
            }
            Stmt::Return(inner) => self.word_and("return", inner.arg.as_deref(), at(inner.span.hi)),
            Stmt::Labeled(labeled) => {
                let label = self.ident(&labeled.label);
                let lead = self.lead(start(labeled.body.as_ref()));
                let gap = if matches!(labeled.body.as_ref(), Stmt::Empty(_)) { ":" } else { ": " };
                cat(vec![label, Doc::Text(gap), lead, self.stmt(&labeled.body)])
            }
            Stmt::Break(inner) => self.jump("break", inner.label.as_ref(), at(inner.span.hi)),
            Stmt::Continue(inner) => self.jump("continue", inner.label.as_ref(), at(inner.span.hi)),
            Stmt::If(inner) => self.if_stmt(inner),
            Stmt::Switch(switch) => self.switch(switch),
            Stmt::Throw(inner) => self.word_and("throw", Some(&inner.arg), at(inner.span.hi)),
            Stmt::Try(inner) => self.try_stmt(inner),
            Stmt::While(inner) => {
                let close = self.source.token(end(inner.test.as_ref()));
                cat(vec![Doc::Text("while "), self.condition(&inner.test, close), self.clause(&inner.body)])
            }
            Stmt::DoWhile(inner) => {
                let body = self.clause(&inner.body);
                let braces = matches!(inner.body.as_ref(), Stmt::Block(_));
                let word = self.joint(end(inner.body.as_ref()), braces);
                let close = self.source.token(end(inner.test.as_ref()));
                let test = self.condition(&inner.test, close);
                cat(vec![Doc::Text("do"), body, word, Doc::Text("while "), test, self.end(at(inner.span.hi))])
            }
            Stmt::For(inner) => self.for_stmt(inner),
            Stmt::ForIn(inner) => self.for_each("for (", &inner.left, " in ", &inner.right, &inner.body),
            Stmt::ForOf(inner) => {
                let word = if inner.is_await { "for await (" } else { "for (" };
                self.for_each(word, &inner.left, " of ", &inner.right, &inner.body)
            }
            Stmt::Decl(decl) => self.decl(decl),
            Stmt::Expr(inner) => cat(vec![self.expr(&inner.expr), self.end(at(inner.span.hi))]),
        }
    }

    /// The comments left before the end of a statement, and its semicolon.
    pub fn end(&mut self, limit: usize) -> Doc<'a> {
        cat(vec![self.tail(limit), Doc::Text(";")])
    }

    fn word_and(&mut self, word: &'static str, arg: Option<&'a Expr>, limit: usize) -> Doc<'a> {
        let arg = arg.map_or(Doc::Nil, |arg| cat(vec![Doc::Text(" "), self.expr(arg)]));
        cat(vec![Doc::Text(word), arg, self.end(limit)])
    }

    fn jump(&mut self, word: &'static str, label: Option<&'a Ident>, limit: usize) -> Doc<'a> {
        let label =
            label.map_or(Doc::Nil, |label| cat(vec![Doc::Text(" "), self.lead(start(label)), self.ident(label)]));
        cat(vec![Doc::Text(word), label, self.end(limit)])
    }

    /// What goes between a part of a statement that ends at `from` and the word that joins the next one: a space, or
    /// a line break after comments and after a part without braces.
    fn joint(&mut self, from: usize, braces: bool) -> Doc<'a> {
        let word = self.source.token(from);
        let trail = self.trail(from, word, false);
        if trail.is_nil() && !self.commented(word) && braces {
            return Doc::Text(" ");
        }
        cat(vec![trail, Doc::Hard, self.lead(word)])
    }

    fn if_stmt(&mut self, inner: &'a IfStmt) -> Doc<'a> {
        let close = self.source.token(end(inner.test.as_ref()));
        let mut parts = vec![Doc::Text("if "), self.condition(&inner.test, close), self.clause(&inner.cons)];
        if let Some(alt) = &inner.alt {
            parts.push(self.joint(end(inner.cons.as_ref()), matches!(inner.cons.as_ref(), Stmt::Block(_))));
            parts.push(Doc::Text("else"));
            parts.push(match alt.as_ref() {
                Stmt::If(next) => {
                    let lead = self.lead(start(next));
                    cat(vec![Doc::Text(" "), lead, self.if_stmt(next)])
                }
                other => self.clause(other),
            });
        }
        cat(parts)
    }

    fn try_stmt(&mut self, inner: &'a TryStmt) -> Doc<'a> {
        let mut parts = vec![Doc::Text("try "), self.block(&inner.block)];
        let mut from = at(inner.block.span.hi);
        if let Some(handler) = &inner.handler {
            parts.extend([self.joint(from, true), Doc::Text("catch ")]);
            if let Some(param) = &handler.param {
                let pat = self.pat(param);
                let close = self.source.token(pat_end(param));
                parts.extend([Doc::Text("("), pat, self.tail(close), Doc::Text(") ")]);
            }
            parts.push(self.block(&handler.body));
            from = at(handler.body.span.hi);
        }
        if let Some(last) = &inner.finalizer {
            parts.extend([self.joint(from, true), Doc::Text("finally "), self.block(last)]);
        }
        cat(parts)
    }

    fn switch(&mut self, switch: &'a SwitchStmt) -> Doc<'a> {
        let close = self.source.token(end(switch.discriminant.as_ref()));
        let head = self.condition(&switch.discriminant, close);
        let cases = self.items(&switch.cases, at(switch.span.hi) - 1, |c| (start(c), end(c)), Self::case);
        cat(vec![Doc::Text("switch "), head, Doc::Text(" "), braced(lines(cases))])
    }

    fn case(&mut self, case: &'a SwitchCase) -> Doc<'a> {
        let (word, from) = match &case.test {
            Some(test) => (cat(vec![Doc::Text("case "), self.expr(test)]), end(test.as_ref())),
            None => (Doc::Text("default"), at(case.span.lo) + "default".len()),
        };
        let colon = self.source.token(from);
        let first = case.cons.first().map_or(at(case.span.hi), start);
        let head = cat(vec![word, self.tail(colon), Doc::Text(":"), self.trail(colon + 1, first, false)]);
        if let [Stmt::Block(block)] = case.cons.as_slice() {
            return cat(vec![head, Doc::Text(" "), self.block(block)]);
        }
        let body = self.stmts(&case.cons, at(case.span.hi));
        if body.is_nil() { head } else { cat(vec![head, indent(cat(vec![Doc::Hard, body]))]) }
    }

    fn for_stmt(&mut self, inner: &'a ForStmt) -> Doc<'a> {
        let mut from = at(inner.span.lo);
        let init = inner.init.as_ref().map_or(Doc::Nil, |init| {
            from = end(init);
            let lead = self.lead(start(init));
            let init = match init {
                VarDeclOrExpr::VarDecl(var) => self.variables(var.declare, var.kind, &var.decls, from),
                VarDeclOrExpr::UsingDecl(using) => self.using(using),
                VarDeclOrExpr::Expr(expr) => self.expr(expr),
            };
            cat(vec![lead, init])
        });
        let mut part = |expr: &'a Option<Box<Expr>>| {
            let Some(expr) = expr else { return Doc::Nil };
            from = end(expr.as_ref());
            cat(vec![Doc::Line, self.expr(expr)])
        };
        let (test, update) = (part(&inner.test), part(&inner.update));
        let close = self.source.seek(from, b')');
        let last = self.tail(close);
        let head = cat(vec![Doc::Soft, init, Doc::Text(";"), test, Doc::Text(";"), update, last]);
        let head = group(cat(vec![Doc::Text("for ("), indent(head), Doc::Soft, Doc::Text(")")]));
        cat(vec![head, self.clause(&inner.body)])
    }

    fn for_each(
        &mut self,
        word: &'static str,
        left: &'a ForHead,
        between: &'static str,
        right: &'a Expr,
        body: &'a Stmt,
    ) -> Doc<'a> {
        let lead = self.lead(start(left));
        let left = match left {
            ForHead::VarDecl(var) => self.variables(var.declare, var.kind, &var.decls, end(left)),
            ForHead::UsingDecl(using) => self.using(using),
            ForHead::Pat(pat) => self.pat(pat),
        };
        let right_doc = self.expr(right);
        let tail = self.tail(self.source.token(end(right)));
        let head = vec![Doc::Text(word), lead, left, Doc::Text(between), right_doc, tail, Doc::Text(")")];
        cat(vec![cat(head), self.clause(body)])
    }

    fn decl(&mut self, decl: &'a Decl) -> Doc<'a> {
        match decl {
            Decl::Class(class) => {
                let declare = if class.declare { Doc::Text("declare ") } else { Doc::Nil };
                let decorators = self.decorators(&class.class.decorators);
                cat(vec![decorators, declare, self.class_rest(Some(&class.ident), &class.class)])
            }
            Decl::Fn(function) => {
                let declare = if function.declare { Doc::Text("declare ") } else { Doc::Nil };
                let end = if function.function.body.is_some() { Doc::Nil } else { Doc::Text(";") };
                cat(vec![declare, self.named_function(Some(&function.ident), &function.function), end])
            }
            Decl::Var(var) => {
                let doc = self.variables(var.declare, var.kind, &var.decls, at(var.span.hi));
                cat(vec![doc, self.end(at(var.span.hi))])
            }
            Decl::Using(using) => cat(vec![self.using(using), self.end(at(using.span.hi))]),
            Decl::TsInterface(interface) => self.interface(interface),
            Decl::TsTypeAlias(alias) => self.alias(alias),
            Decl::TsEnum(inner) => self.enumeration(inner),
            Decl::TsModule(module) => self.namespace(module),
        }
    }

    /// A declaration after `export` or on its own.
    pub fn exported(&mut self, decl: &'a Decl) -> Doc<'a> {
        let lead = self.lead(start(decl));
        cat(vec![lead, self.decl(decl)])
    }

    fn using(&mut self, using: &'a rtc_swc::ast::UsingDecl) -> Doc<'a> {
        let word = Doc::Text(if using.is_await { "await using " } else { "using " });
        cat(vec![word, self.declarators(&using.decls, end(using))])
    }

    fn variables(&mut self, declare: bool, kind: VarDeclKind, decls: &'a [VarDeclarator], close: usize) -> Doc<'a> {
        let declare = if declare { Doc::Text("declare ") } else { Doc::Nil };
        let word = Doc::Text(match kind {
            VarDeclKind::Var => "var ",
            VarDeclKind::Let => "let ",
            VarDeclKind::Const => "const ",
        });
        cat(vec![declare, word, self.declarators(decls, close)])
    }

    fn declarators(&mut self, decls: &'a [VarDeclarator], close: usize) -> Doc<'a> {
        let last = decls.last().map_or(close, |d| declarator(d).1);
        let items = self.items(decls, last, declarator, Self::declarator);
        let gap = if decls.iter().any(|d| d.init.is_some()) { Doc::Hard } else { Doc::Line };
        let count = items.items.len();
        let mut parts = Vec::new();
        let mut first = Doc::Nil;
        for (at, item) in items.items.into_iter().enumerate() {
            let comma = if at + 1 < count { Doc::Text(",") } else { Doc::Nil };
            let doc = cat(vec![item.doc, comma, item.trail]);
            if at == 0 {
                first = doc;
            } else {
                parts.extend([gap.clone(), doc]);
            }
        }
        if parts.is_empty() { first } else { group(cat(vec![first, indent(cat(parts))])) }
    }

    fn declarator(&mut self, decl: &'a VarDeclarator) -> Doc<'a> {
        let name = match &decl.name {
            Pat::Ident(ident) => self.binding(ident, decl.definite),
            other => self.pat(other),
        };
        let Some(init) = &decl.init else { return name };
        cat(vec![name, Doc::Text(" "), self.assigned("=", init)])
    }
}

/// Where a variable starts and ends, with its type.
fn declarator(decl: &VarDeclarator) -> (usize, usize) {
    (at(decl.span().lo), end(decl).max(pat_end(&decl.name)))
}
