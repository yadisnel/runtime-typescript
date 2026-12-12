//! Checking of declarations and statements (007 T005): hoisting, variables with their annotations, functions with
//! their parameters and returns, and the control flow of definite assignment.

use rtc_swc::ast::{
    Decl, ExportSpecifier, ForHead, Function, Module, ModuleDecl, ModuleExportName, ModuleItem, Pat, Stmt, TsTypeAnn,
    VarDecl, VarDeclKind,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, ReturnContext, SymbolKind};
use crate::codes;
use crate::intern::{Parameter, Signature, Type, TypeId, well_known};

/// The length of the `return` keyword, where the official compiler reports a returned value that does not fit.
const RETURN_KEYWORD: u32 = 6;

impl Checker {
    /// Checks a module.
    pub fn check_module(&mut self, module: &Module) {
        for item in &module.body {
            match item {
                ModuleItem::Stmt(stmt) => self.hoist(stmt),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.hoist_decl(&export.decl),
                ModuleItem::ModuleDecl(_) => {}
            }
        }
        for item in &module.body {
            match item {
                ModuleItem::Stmt(stmt) => self.check_stmt(stmt),
                ModuleItem::ModuleDecl(decl) => self.check_module_decl(decl),
            }
        }
    }

    fn check_module_decl(&mut self, decl: &ModuleDecl) {
        match decl {
            ModuleDecl::ExportDecl(export) => self.check_decl(&export.decl),
            ModuleDecl::ExportDefaultExpr(export) => {
                self.check_expr(&export.expr, None);
            }
            ModuleDecl::ExportNamed(named) if named.src.is_none() => {
                for specifier in &named.specifiers {
                    if let ExportSpecifier::Named(named) = specifier
                        && let ModuleExportName::Ident(ident) = &named.orig
                    {
                        self.read_name(ident);
                    }
                }
            }
            _ => {}
        }
    }

    /// Declares what a statement binds before the statements of its block run: functions with their signatures,
    /// types, and `let` and `const` names in their temporal dead zone.
    fn hoist(&mut self, stmt: &Stmt) {
        if let Stmt::Decl(decl) = stmt {
            self.hoist_decl(decl);
        }
    }

    fn hoist_decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Fn(function) => {
                let ty = self.declared_signature(&function.function);
                self.declare(&function.ident.sym, ty, SymbolKind::Function, function.ident.span);
            }
            Decl::Var(var) => {
                let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
                for declarator in &var.decls {
                    if let Pat::Ident(binding) = &declarator.name {
                        self.declare(&binding.id.sym, well_known::ERROR, kind, binding.id.span);
                    }
                }
            }
            Decl::TsTypeAlias(alias) => {
                let ty = self.resolve(&alias.type_ann);
                self.declare_type(&alias.id.sym, ty);
            }
            Decl::TsInterface(interface) => {
                let ty = self.object_type(&interface.body.body);
                self.declare_type(&interface.id.sym, ty);
            }
            _ => {}
        }
    }

    /// The type of a function from its annotations, before its body is checked.
    fn declared_signature(&mut self, function: &Function) -> TypeId {
        let params = function.params.iter().map(|param| self.parameter(&param.pat, None)).collect();
        let ret = function.return_type.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
        self.types.intern(Type::Object { properties: Vec::new(), calls: vec![Signature { params, ret }] })
    }

    /// A parameter's type: its annotation, else the type the context gives it, else the error type.
    fn parameter(&mut self, pat: &Pat, contextual: Option<&Parameter>) -> Parameter {
        match pat {
            Pat::Ident(binding) => {
                let ty = match (&binding.type_ann, contextual) {
                    (Some(annotation), _) => self.resolve(&annotation.type_ann),
                    (None, Some(context)) => context.ty,
                    (None, None) => well_known::ERROR,
                };
                Parameter { name: binding.id.sym.to_string(), ty, optional: binding.id.optional, rest: false }
            }
            Pat::Assign(assign) => Parameter { optional: true, ..self.parameter(&assign.left, contextual) },
            Pat::Rest(rest) => {
                let ty = rest.type_ann.as_ref().map_or(well_known::ERROR, |t| self.resolve(&t.type_ann));
                Parameter { name: "args".to_owned(), ty, optional: false, rest: true }
            }
            _ => Parameter { name: "__0".to_owned(), ty: well_known::ERROR, optional: false, rest: false },
        }
    }

    /// Checks the statements of a block in a new scope.
    pub fn check_block(&mut self, stmts: &[Stmt]) {
        self.push_scope();
        for stmt in stmts {
            self.hoist(stmt);
        }
        for stmt in stmts {
            self.check_stmt(stmt);
        }
        self.pop_scope();
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Decl(decl) => self.check_decl(decl),
            Stmt::Expr(expr) => {
                self.check_expr(&expr.expr, None);
            }
            Stmt::Block(block) => self.check_block(&block.stmts),
            Stmt::Return(ret) => self.check_return(ret.span, ret.arg.as_deref()),
            Stmt::If(branch) => {
                self.check_expr(&branch.test, None);
                let before = self.assigned_state();
                self.check_stmt(&branch.cons);
                let then = self.assigned_state();
                self.restore_assigned(&before);
                if let Some(alt) = &branch.alt {
                    self.check_stmt(alt);
                }
                let otherwise = self.assigned_state();
                let merged: Vec<bool> = then.iter().zip(&otherwise).map(|(a, b)| *a && *b).collect();
                self.restore_assigned(&merged);
            }
            Stmt::While(looping) => {
                self.check_expr(&looping.test, None);
                self.check_loop_body(&looping.body);
            }
            Stmt::ForOf(looping) => {
                let iterated = self.check_expr(&looping.right, None);
                let element = self.element_of(iterated);
                self.push_scope();
                if let ForHead::VarDecl(var) = &looping.left {
                    self.bind_loop_variable(var, element);
                }
                self.check_loop_body(&looping.body);
                self.pop_scope();
            }
            _ => {}
        }
    }

    /// Checks the body of a loop, which may not run: what it assigns is not definitely assigned after it.
    fn check_loop_body(&mut self, body: &Stmt) {
        let before = self.assigned_state();
        self.check_stmt(body);
        let after = self.assigned_state();
        let kept: Vec<bool> = before.iter().chain(after.iter().skip(before.len())).copied().collect();
        self.restore_assigned(&kept);
    }

    fn bind_loop_variable(&mut self, var: &VarDecl, element: TypeId) {
        let kind = if var.kind == VarDeclKind::Const { SymbolKind::Const } else { SymbolKind::Let };
        for declarator in &var.decls {
            if let Pat::Ident(binding) = &declarator.name {
                let index = self.declare(&binding.id.sym, element, kind, binding.id.span);
                self.symbols[index].reached = true;
                self.symbols[index].assigned = true;
            }
        }
    }

    /// The type of the elements a `for…of` loop over a value of type `iterated` reads.
    pub fn element_of(&mut self, iterated: TypeId) -> TypeId {
        match self.types.get(iterated).clone() {
            Type::Array { element, .. } => element,
            Type::Tuple { elements, .. } => self.types.union(&elements),
            Type::String | Type::StringLiteral(_) => well_known::STRING,
            _ => well_known::ERROR,
        }
    }

    fn assigned_state(&self) -> Vec<bool> {
        self.symbols.iter().map(|s| s.assigned).collect()
    }

    fn restore_assigned(&mut self, state: &[bool]) {
        for (symbol, assigned) in self.symbols.iter_mut().zip(state) {
            symbol.assigned = *assigned;
        }
    }

    fn check_decl(&mut self, decl: &Decl) {
        match decl {
            Decl::Var(var) => self.check_var(var),
            Decl::Fn(function) => {
                let ty = self.check_function(
                    &function.function.params,
                    function.function.body.as_ref().map(|b| b.stmts.as_slice()),
                    function.function.return_type.as_deref(),
                    None,
                );
                if let Some(index) = self.lookup(&function.ident.sym) {
                    self.symbols[index].ty = ty;
                }
            }
            _ => {}
        }
    }

    fn check_var(&mut self, var: &VarDecl) {
        for declarator in &var.decls {
            let Pat::Ident(binding) = &declarator.name else {
                if let Some(init) = &declarator.init {
                    self.check_expr(init, None);
                }
                continue;
            };
            let declared = binding.type_ann.as_ref().map(|t| self.resolve(&t.type_ann));
            let ty = match (declared, &declarator.init) {
                (Some(target), Some(init)) => {
                    self.check_against(init, target, binding.id.span, false);
                    target
                }
                (Some(target), None) => target,
                (None, Some(init)) => {
                    let ty = self.check_expr(init, None);
                    if var.kind == VarDeclKind::Const { ty } else { self.types.widen(ty) }
                }
                (None, None) => well_known::ERROR,
            };
            if let Some(index) = self.lookup(&binding.id.sym) {
                let symbol = &mut self.symbols[index];
                symbol.ty = ty;
                symbol.reached = true;
                symbol.assigned = declarator.init.is_some() || declared.is_none();
            }
        }
    }

    fn check_return(&mut self, span: Span, arg: Option<&rtc_swc::ast::Expr>) {
        let Some(arg) = arg else { return };
        let declared = self.returns.last().and_then(|r| r.declared);
        let keyword = Span { lo: span.lo, hi: span.lo + rtc_swc::common::BytePos(RETURN_KEYWORD) };
        let ty = if let Some(target) = declared {
            self.check_against(arg, target, keyword, false);
            target
        } else {
            let ty = self.check_expr(arg, None);
            self.types.widen(ty)
        };
        if let Some(context) = self.returns.last_mut() {
            context.returned.push(ty);
        }
    }

    /// Checks a function's parameters and body and returns its type. `contextual` is the signature the context
    /// expects, which types unannotated parameters; without it, an unannotated parameter is `type::implicit-any`
    /// (TS7006).
    pub fn check_function(
        &mut self,
        params: &[rtc_swc::ast::Param],
        body: Option<&[Stmt]>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        let pats: Vec<&Pat> = params.iter().map(|p| &p.pat).collect();
        self.check_callable(&pats, body.map(Body::Block), return_type, contextual)
    }

    /// Checks parameters and a body of a function or an arrow and returns its type.
    pub fn check_callable(
        &mut self,
        params: &[&Pat],
        body: Option<Body<'_>>,
        return_type: Option<&TsTypeAnn>,
        contextual: Option<&Signature>,
    ) -> TypeId {
        self.push_scope();
        let mut signature_params = Vec::new();
        for (i, pat) in params.iter().enumerate() {
            let context = contextual.and_then(|c| c.params.get(i));
            let param = self.parameter(pat, context);
            if let Pat::Ident(binding) = pat
                && binding.type_ann.is_none()
                && context.is_none()
            {
                let message = format!("Parameter '{}' implicitly has an 'any' type.", binding.id.sym);
                self.report(codes::IMPLICIT_ANY, binding.id.span, message);
            }
            if let Some(name) = binding_name(pat) {
                self.declare(&name.0, param.ty, SymbolKind::Parameter, name.1);
            }
            signature_params.push(param);
        }
        let declared = return_type.map(|t| self.resolve(&t.type_ann));
        self.returns.push(ReturnContext { declared, returned: Vec::new() });
        let mut expression_type = None;
        match body {
            Some(Body::Block(stmts)) => self.check_block(stmts),
            Some(Body::Expr(expr)) => {
                let ty = match declared {
                    Some(target) => {
                        self.check_against(expr, target, expr.span(), false);
                        target
                    }
                    None => self.check_expr(expr, contextual.map(|c| c.ret)),
                };
                expression_type = Some(ty);
            }
            None => {}
        }
        let context = self.returns.pop().expect("the function's return context");
        self.pop_scope();
        if let (Some(Body::Block(stmts)), Some(annotation), Some(target)) = (body, return_type, declared) {
            self.check_all_paths_return(stmts, annotation, target);
        }
        let ret = match (declared, expression_type) {
            (Some(target), _) => target,
            (None, Some(ty)) => self.types.widen(ty),
            (None, None) if context.returned.is_empty() => well_known::VOID,
            (None, None) => self.types.union(&context.returned),
        };
        self.types
            .intern(Type::Object { properties: Vec::new(), calls: vec![Signature { params: signature_params, ret }] })
    }

    /// TS2366: a function whose return type does not take `undefined` must not reach the end of its body.
    fn check_all_paths_return(&mut self, stmts: &[Stmt], annotation: &TsTypeAnn, target: TypeId) {
        let takes_undefined =
            matches!(self.types.get(target), Type::Void | Type::Undefined | Type::Unknown | Type::Error | Type::Never)
                || self.types.members(target).contains(&well_known::UNDEFINED);
        if takes_undefined || stmts.iter().any(always_leaves) {
            return;
        }
        self.report(
            codes::NOT_ALL_PATHS_RETURN,
            annotation.type_ann.span(),
            "Function lacks ending return statement and return type does not include 'undefined'.".to_owned(),
        );
    }
}

/// The body of a function or of an arrow.
#[derive(Clone, Copy)]
pub enum Body<'a> {
    /// A block of statements.
    Block(&'a [Stmt]),
    /// The expression of an arrow.
    Expr(&'a rtc_swc::ast::Expr),
}

/// The name a parameter binds and its span.
fn binding_name(pat: &Pat) -> Option<(String, Span)> {
    match pat {
        Pat::Ident(binding) => Some((binding.id.sym.to_string(), binding.id.span)),
        Pat::Assign(assign) => binding_name(&assign.left),
        Pat::Rest(rest) => binding_name(&rest.arg),
        _ => None,
    }
}

/// Whether control never goes past `stmt`: it returns or throws on every path.
fn always_leaves(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) | Stmt::Throw(_) => true,
        Stmt::Block(block) => block.stmts.iter().any(always_leaves),
        Stmt::If(branch) => branch.alt.as_ref().is_some_and(|alt| always_leaves(&branch.cons) && always_leaves(alt)),
        _ => false,
    }
}
