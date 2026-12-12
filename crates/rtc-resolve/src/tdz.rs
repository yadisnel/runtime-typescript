//! The reads of `module::tdz-certain` (006 FR-013): names that a module's top level reads for sure when it runs,
//! outside function bodies and outside branches that may not run, and the bindings a module exports with their kind.
//! The walk is conservative: what it cannot tell for sure it leaves out, so a report is always a real read.

use std::collections::BTreeMap;

use rtc_swc::ast::{
    BinaryOp, Callee, Class, ClassMember, Decl, DefaultDecl, Expr, MemberProp, Module, ModuleDecl, ModuleExportName,
    ModuleItem, OptChainBase, Pat, Prop, PropName, PropOrSpread, Stmt, VarDeclKind,
};

/// A name read at the top level, or a member of a namespace import read there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read {
    /// The local name.
    pub(crate) local: String,
    /// The member read through it, for `ns.member`.
    pub(crate) member: Option<String>,
    /// Its first byte.
    pub(crate) start: u32,
    /// The byte after it.
    pub(crate) end: u32,
}

/// How an exported binding starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binding {
    /// `let`, `const`, `class` or `export default <expression>`: unusable until its statement runs.
    Tdz,
    /// A function declaration or a `var`: usable before the module runs.
    Ready,
}

/// The names the top level of `module` reads for sure, in file order.
pub(crate) fn top_level_reads(module: &Module) -> Vec<Read> {
    let mut walk = Walk::default();
    for item in &module.body {
        match item {
            ModuleItem::Stmt(Stmt::Expr(stmt)) => walk.expr(&stmt.expr),
            ModuleItem::Stmt(Stmt::Decl(decl))
            | ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(rtc_swc::ast::ExportDecl { decl, .. })) => {
                walk.decl(decl);
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => walk.expr(&export.expr),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                if let DefaultDecl::Class(class) = &export.decl {
                    walk.class(&class.class);
                }
            }
            _ => {}
        }
    }
    walk.reads
}

/// The bindings `module` exports by name, with their kind; re-exports from other modules are left out.
pub(crate) fn exported_bindings(module: &Module) -> BTreeMap<String, Binding> {
    let mut locals = BTreeMap::new();
    let mut exports = BTreeMap::new();
    for item in &module.body {
        match item {
            ModuleItem::Stmt(Stmt::Decl(decl)) => declare(decl, &mut locals),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                declare(&export.decl, &mut locals);
                declare(&export.decl, &mut exports);
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(_)) => {
                exports.insert("default".to_owned(), Binding::Tdz);
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                let binding = if matches!(export.decl, DefaultDecl::Fn(_)) { Binding::Ready } else { Binding::Tdz };
                exports.insert("default".to_owned(), binding);
            }
            _ => {}
        }
    }
    // `export { a as b }` without `from`: its names are local, so each is a named specifier of an identifier.
    let local_exports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(named)) if named.src.is_none() => Some(&named.specifiers),
        _ => None,
    });
    for spec in local_exports.flatten() {
        if let rtc_swc::ast::ExportSpecifier::Named(spec) = spec
            && let Some(binding) = locals.get(&name(&spec.orig))
        {
            exports.insert(spec.exported.as_ref().map_or_else(|| name(&spec.orig), name), *binding);
        }
    }
    exports
}

/// The text of a module export name; a string name with a lone surrogate keeps U+FFFD in its place.
pub(crate) fn name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(ident) => ident.sym.to_string(),
        ModuleExportName::Str(s) => s.value.to_string_lossy().into_owned(),
    }
}

/// Records the names a declaration binds.
fn declare(decl: &Decl, into: &mut BTreeMap<String, Binding>) {
    match decl {
        Decl::Fn(f) => {
            into.insert(f.ident.sym.to_string(), Binding::Ready);
        }
        Decl::Class(c) => {
            into.insert(c.ident.sym.to_string(), Binding::Tdz);
        }
        Decl::Var(var) => {
            let binding = if var.kind == VarDeclKind::Var { Binding::Ready } else { Binding::Tdz };
            for declarator in &var.decls {
                if let Pat::Ident(ident) = &declarator.name {
                    into.insert(ident.id.sym.to_string(), binding);
                }
            }
        }
        _ => {}
    }
}

/// The walk over what runs for sure.
#[derive(Default)]
struct Walk {
    reads: Vec<Read>,
}

impl Walk {
    fn read(&mut self, local: &str, member: Option<String>, span: rtc_swc::common::Span) {
        let (start, end) = (crate::graph::offset(span.lo), crate::graph::offset(span.hi));
        self.reads.push(Read { local: local.to_owned(), member, start, end });
    }

    fn decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Var(var) => {
                for init in var.decls.iter().filter_map(|d| d.init.as_deref()) {
                    self.expr(init);
                }
            }
            Decl::Class(class) => self.class(&class.class),
            _ => {}
        }
    }

    /// A class runs its `extends` expression, its computed keys and its static fields when it is defined.
    fn class(&mut self, class: &Class) {
        if let Some(parent) = class.super_class.as_deref() {
            self.expr(parent);
        }
        for member in &class.body {
            if let ClassMember::ClassProp(prop) = member {
                if let PropName::Computed(key) = &prop.key {
                    self.expr(&key.expr);
                }
                if prop.is_static
                    && let Some(value) = prop.value.as_deref()
                {
                    self.expr(value);
                }
            }
        }
    }

    fn exprs<'a>(&mut self, list: impl IntoIterator<Item = &'a Expr>) {
        for e in list {
            self.expr(e);
        }
    }

    fn expr(&mut self, expr: &Expr) {
        if let Some(inner) = wrapped(expr) {
            return self.expr(inner);
        }
        match expr {
            Expr::Ident(ident) => self.read(&ident.sym, None, ident.span),
            Expr::Array(array) => self.exprs(array.elems.iter().flatten().map(|e| &*e.expr)),
            Expr::Object(object) => self.object(&object.props),
            Expr::Bin(bin) => {
                self.expr(&bin.left);
                let lazy = matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing);
                if !lazy {
                    self.expr(&bin.right);
                }
            }
            Expr::Member(member) => self.member(member),
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &call.callee {
                    self.expr(callee);
                }
                self.exprs(call.args.iter().map(|a| &*a.expr));
            }
            Expr::New(new) => {
                self.expr(&new.callee);
                self.exprs(new.args.iter().flatten().map(|a| &*a.expr));
            }
            Expr::Seq(seq) => self.exprs(seq.exprs.iter().map(|e| &**e)),
            Expr::Tpl(tpl) => self.exprs(tpl.exprs.iter().map(|e| &**e)),
            Expr::TaggedTpl(tagged) => {
                self.expr(&tagged.tag);
                self.exprs(tagged.tpl.exprs.iter().map(|e| &**e));
            }
            Expr::Class(class) => self.class(&class.class),
            // Function bodies run later, if at all; literals and `this` read no binding; JSX is left out of the walk,
            // which keeps the report to reads it is sure of.
            _ => {}
        }
    }

    fn object(&mut self, props: &[PropOrSpread]) {
        for prop in props {
            match prop {
                PropOrSpread::Spread(spread) => self.expr(&spread.expr),
                PropOrSpread::Prop(prop) => match &**prop {
                    Prop::Shorthand(ident) => self.read(&ident.sym, None, ident.span),
                    Prop::KeyValue(pair) => {
                        if let PropName::Computed(key) = &pair.key {
                            self.expr(&key.expr);
                        }
                        self.expr(&pair.value);
                    }
                    _ => {}
                },
            }
        }
    }

    fn member(&mut self, member: &rtc_swc::ast::MemberExpr) {
        if let (Expr::Ident(ns), MemberProp::Ident(prop)) = (&*member.obj, &member.prop) {
            return self.read(&ns.sym, Some(prop.sym.to_string()), member.span);
        }
        self.expr(&member.obj);
        if let MemberProp::Computed(key) = &member.prop {
            self.expr(&key.expr);
        }
    }
}

/// The one expression an expression evaluates first for sure, when it wraps or leads with one: the operand of a
/// unary operator, the right of an assignment, the test of a conditional, the base of an optional chain, an
/// awaited value, a parenthesized one or one under a TypeScript assertion.
fn wrapped(expr: &Expr) -> Option<&Expr> {
    Some(match expr {
        Expr::Unary(unary) => &unary.arg,
        Expr::Assign(assign) => &assign.right,
        Expr::Cond(cond) => &cond.test,
        Expr::OptChain(chain) => match &*chain.base {
            OptChainBase::Member(member) => &member.obj,
            OptChainBase::Call(call) => &call.callee,
        },
        Expr::Paren(inner) => &inner.expr,
        Expr::Await(inner) => &inner.arg,
        Expr::TsAs(inner) => &inner.expr,
        Expr::TsNonNull(inner) => &inner.expr,
        Expr::TsSatisfies(inner) => &inner.expr,
        Expr::TsConstAssertion(inner) => &inner.expr,
        Expr::TsTypeAssertion(inner) => &inner.expr,
        Expr::TsInstantiation(inner) => &inner.expr,
        _ => return None,
    })
}
