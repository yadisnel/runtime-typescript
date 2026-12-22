//! The pieces of a module the rules look at, gathered in one walk.

use rtc_swc::ast::{
    ArrowFunctionBody, CatchClause, Class, ClassMember, Constructor, Decl, Expr, Function, Module, ModuleItem, Pat,
    PropName, Stmt, TsKeywordTypeKind, TsType, TsTypeElement,
};
use rtc_swc::common::Span;
use rtc_syntax::walk::{self, Visit};

/// A variable, a parameter or a field, with its type and its first value.
#[derive(Clone, Copy, Debug)]
pub struct Slot<'a> {
    pub name: &'a str,
    pub span: Span,
    pub ty: Option<&'a TsType>,
    pub init: Option<&'a Expr>,
}

/// An expression whose value nobody takes.
#[derive(Clone, Copy, Debug)]
pub struct Dropped<'a> {
    pub expr: &'a Expr,
    /// Whether an `await` may stand there.
    pub awaits: bool,
}

/// The pieces of a module.
#[derive(Debug, Default)]
pub struct Nodes<'a> {
    pub exprs: Vec<&'a Expr>,
    /// Each list of statements that run one after another.
    pub lists: Vec<Vec<&'a Stmt>>,
    pub loops: Vec<&'a Stmt>,
    pub catches: Vec<&'a CatchClause>,
    pub dropped: Vec<Dropped<'a>>,
    pub slots: Vec<Slot<'a>>,
    pub types: Vec<&'a TsType>,
}

impl<'a> Nodes<'a> {
    #[must_use]
    pub fn of(module: &'a Module) -> Self {
        let mut gather = Gather { nodes: Self::default(), awaits: true };
        let stmts = module.body.iter().filter_map(|item| match item {
            ModuleItem::Stmt(stmt) => Some(stmt),
            ModuleItem::ModuleDecl(_) => None,
        });
        gather.nodes.lists.push(stmts.collect());
        walk::walk_module(&mut gather, module);
        gather.nodes
    }
}

/// Whether a type is written `number`.
#[must_use]
pub fn is_number(ty: &TsType) -> bool {
    matches!(ty, TsType::TsKeywordType(word) if word.kind == TsKeywordTypeKind::TsNumberKeyword)
}

struct Gather<'a> {
    nodes: Nodes<'a>,
    awaits: bool,
}

impl<'a> Gather<'a> {
    fn list(&mut self, stmts: &'a [Stmt]) {
        self.nodes.lists.push(stmts.iter().collect());
    }

    fn within(&mut self, awaits: bool, body: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.awaits, awaits);
        body(self);
        self.awaits = outer;
    }

    fn field(&mut self, key: &'a PropName, ty: Option<&'a TsType>, init: Option<&'a Expr>) {
        let (name, span) = match key {
            PropName::Ident(name) => (&*name.sym, name.span),
            PropName::Str(str) => (crate::names::str_text(str), str.span),
            _ => return,
        };
        self.nodes.slots.push(Slot { name, span, ty, init });
    }
}

impl<'a> Visit<'a> for Gather<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Block(block) => self.list(&block.stmts),
            Stmt::Switch(switch) => switch.cases.iter().for_each(|case| self.list(&case.cons)),
            Stmt::Try(attempt) => {
                self.list(&attempt.block.stmts);
                if let Some(handler) = &attempt.handler {
                    self.list(&handler.body.stmts);
                    self.nodes.catches.push(handler);
                }
                attempt.finalizer.iter().for_each(|block| self.list(&block.stmts));
            }
            Stmt::Expr(dropped) => self.nodes.dropped.push(Dropped { expr: &dropped.expr, awaits: self.awaits }),
            Stmt::For(_) | Stmt::ForOf(_) => self.nodes.loops.push(stmt),
            _ => {}
        }
        walk::walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl {
            for declarator in &var.decls {
                if let Pat::Ident(ident) = &declarator.name
                    && let Some(init) = &declarator.init
                {
                    // The walk over the pattern finds the one with a type.
                    let ty = ident.type_ann.as_ref().map(|ann| ann.type_ann.as_ref());
                    let slot = Slot { name: &ident.id.sym, span: ident.id.span, ty, init: Some(init) };
                    self.nodes.slots.push(slot);
                }
            }
        }
        walk::walk_decl(self, decl);
    }

    fn pat(&mut self, pat: &'a Pat) {
        if let Pat::Ident(ident) = pat
            && let Some(ann) = &ident.type_ann
            && self.nodes.slots.last().is_none_or(|slot| slot.span != ident.id.span)
        {
            self.nodes.slots.push(Slot {
                name: &ident.id.sym,
                span: ident.id.span,
                ty: Some(&ann.type_ann),
                init: None,
            });
        }
        walk::walk_pat(self, pat);
    }

    fn expr(&mut self, expr: &'a Expr) {
        self.nodes.exprs.push(expr);
        if let Expr::Arrow(arrow) = expr {
            if let ArrowFunctionBody::FunctionBody(body) = arrow.body.as_ref() {
                self.list(&body.stmts);
            }
            return self.within(arrow.is_async, |gather| walk::walk_expr(gather, expr));
        }
        walk::walk_expr(self, expr);
    }

    fn function(&mut self, function: &'a Function) {
        function.body.iter().for_each(|body| self.list(&body.stmts));
        self.within(function.is_async, |gather| walk::walk_function(gather, function));
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        constructor.body.iter().for_each(|body| self.list(&body.stmts));
        self.within(false, |gather| walk::walk_constructor(gather, constructor));
    }

    fn class(&mut self, class: &'a Class) {
        for member in &class.body {
            match member {
                ClassMember::ClassProp(prop) => {
                    let ty = prop.type_ann.as_ref().map(|ann| ann.type_ann.as_ref());
                    self.field(&prop.key, ty, prop.value.as_deref());
                }
                ClassMember::PrivateProp(prop) => {
                    let ty = prop.type_ann.as_ref().map(|ann| ann.type_ann.as_ref());
                    let init = prop.value.as_deref();
                    self.nodes.slots.push(Slot { name: &prop.key.name, span: prop.key.span, ty, init });
                }
                ClassMember::StaticBlock(block) => self.list(&block.body.stmts),
                _ => {}
            }
        }
        self.within(false, |gather| walk::walk_class(gather, class));
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        self.nodes.types.push(ty);
        walk::walk_type(self, ty);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        if let TsTypeElement::TsPropertySignature(prop) = member
            && let Expr::Ident(name) = prop.key.as_ref()
            && !prop.computed
        {
            let ty = prop.type_ann.as_ref().map(|ann| ann.type_ann.as_ref());
            self.nodes.slots.push(Slot { name: &name.sym, span: name.span, ty, init: None });
        }
        walk::walk_type_element(self, member);
    }
}
