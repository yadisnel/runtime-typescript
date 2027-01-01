//! The pieces of a module the rules look at, gathered in one walk.

use std::collections::HashSet;

use rtc_swc::ast::{
    ArrowFunctionBody, BindingIdent, CatchClause, Class, ClassMember, Constructor, Decl, Expr, Function, Module,
    ModuleItem, ObjectPatProp, ParamOrTsParamProp, Pat, PropName, Stmt, TsKeywordTypeKind, TsParamPropParam, TsType,
    TsTypeElement,
};
use rtc_swc::common::{BytePos, Span};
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
        let mut gather = Gather { nodes: Self::default(), awaits: true, named: HashSet::new() };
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
    /// Where the names of variables and of parameters that have a slot start.
    named: HashSet<BytePos>,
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

    /// The slot of a variable or a parameter, which the walk reaches twice: with its first value, and by itself.
    fn variable(&mut self, ident: &'a BindingIdent, init: Option<&'a Expr>) {
        if self.named.insert(ident.id.span.lo) {
            let ty = ident.type_ann.as_ref().map(|ann| ann.type_ann.as_ref());
            self.nodes.slots.push(Slot { name: &ident.id.sym, span: ident.id.span, ty, init });
        }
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
                    self.variable(ident, Some(init));
                }
            }
        }
        walk::walk_decl(self, decl);
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Ident(ident) if ident.type_ann.is_some() => self.variable(ident, None),
            Pat::Assign(assign) => {
                if let Pat::Ident(ident) = assign.left.as_ref() {
                    self.variable(ident, Some(&assign.right));
                }
            }
            Pat::Object(object) => {
                for prop in &object.props {
                    if let ObjectPatProp::Assign(prop) = prop
                        && let Some(value) = &prop.value
                    {
                        self.variable(&prop.key, Some(value));
                    }
                }
            }
            _ => {}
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
        for param in &constructor.params {
            let ParamOrTsParamProp::TsParamProp(prop) = param else { continue };
            match &prop.param {
                TsParamPropParam::Ident(ident) => self.variable(ident, None),
                TsParamPropParam::Assign(assign) => {
                    if let Pat::Ident(ident) = assign.left.as_ref() {
                        self.variable(ident, Some(&assign.right));
                    }
                }
            }
        }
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
