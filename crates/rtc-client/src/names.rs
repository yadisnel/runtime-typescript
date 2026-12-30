//! The names of the variables of a module. [`resolve`] gives each variable a number, which goes in each identifier that
//! names it, so that the passes after it do not think of scopes: `binding(name)` is 0 for a name of the browser.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::{
    ArrayPat, ArrowExpr, ArrowFunctionBody, AssignTarget, AssignTargetPat, BlockStmt, Callee, Class, ClassMember, Decl,
    DefaultDecl, ExportSpecifier, Expr, ForHead, Function, Ident, IdentName, ImportSpecifier, KeyValuePatProp,
    KeyValueProp, MemberProp, Module, ModuleDecl, ModuleExportName, ModuleItem, ObjectPat, ObjectPatProp, OptChainBase,
    ParamOrTsParamProp, Pat, Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, SuperProp, VarDecl, VarDeclKind,
    VarDeclOrExpr,
};
use rtc_swc::common::SyntaxContext;

/// The number of the variable that `name` names, 0 when no scope of the module declares it.
pub(crate) fn binding(name: &Ident) -> u32 {
    name.ctxt.binding()
}

/// What reads or changes the names of a module.
pub(crate) trait Names {
    /// Enters a scope with the variables `declared`.
    fn open(&mut self, _declared: &[Ident]) {}
    /// Leaves it.
    fn close(&mut self) {}
    /// A name where it is declared, read or written.
    fn ident(&mut self, name: &mut Ident);
}

/// Gives numbers to the variables of modules.
#[derive(Debug, Default)]
pub(crate) struct Numbering {
    last: u32,
}

impl Numbering {
    pub fn next(&mut self) -> SyntaxContext {
        self.last += 1;
        SyntaxContext::of_binding(self.last)
    }
}

/// Gives a number to each variable of `module`, and the numbers of those at its top level by their names.
pub(crate) fn resolve(module: &mut Module, numbering: &mut Numbering) -> HashMap<String, SyntaxContext> {
    let mut resolver = Resolver { numbering, scopes: Vec::new(), top: HashMap::new() };
    walk(module, &mut resolver);
    resolver.top
}

struct Resolver<'n> {
    numbering: &'n mut Numbering,
    scopes: Vec<HashMap<String, SyntaxContext>>,
    top: HashMap<String, SyntaxContext>,
}

impl Names for Resolver<'_> {
    fn open(&mut self, declared: &[Ident]) {
        let mut scope = HashMap::new();
        for name in declared {
            // The same name again is the other declaration of a `var`.
            scope.entry(name.sym.to_string()).or_insert_with(|| self.numbering.next());
        }
        if self.scopes.is_empty() {
            self.top.clone_from(&scope);
        }
        self.scopes.push(scope);
    }

    fn close(&mut self) {
        self.scopes.pop();
    }

    fn ident(&mut self, name: &mut Ident) {
        let found = self.scopes.iter().rev().find_map(|scope| scope.get(&*name.sym));
        name.ctxt = found.copied().unwrap_or_default();
    }
}

/// Gives each name of `module` to `f`.
pub(crate) fn each(module: &mut Module, f: &mut dyn FnMut(&mut Ident)) {
    walk(module, &mut Each(f));
}

/// Gives each name of `stmt` to `f`.
pub(crate) fn each_of(stmt: &mut Stmt, f: &mut dyn FnMut(&mut Ident)) {
    Walk { names: &mut Each(f) }.stmt(stmt);
}

struct Each<'f>(&'f mut dyn FnMut(&mut Ident));

impl Names for Each<'_> {
    fn ident(&mut self, name: &mut Ident) {
        (self.0)(name);
    }
}

/// Walks the names of `module`, each scope with its variables. `{ a }` becomes `{ a: a }`, where the second one is a name.
pub(crate) fn walk(module: &mut Module, names: &mut dyn Names) {
    let mut declared = Vec::new();
    for item in &module.body {
        match item {
            ModuleItem::Stmt(stmt) => {
                lexical(stmt, &mut declared);
                hoisted(stmt, &mut declared);
            }
            ModuleItem::ModuleDecl(decl) => exported(decl, &mut declared),
        }
    }
    names.open(&declared);
    let mut walk = Walk { names };
    module.body.iter_mut().for_each(|item| walk.item(item));
    walk.names.close();
}

fn exported(decl: &ModuleDecl, declared: &mut Vec<Ident>) {
    match decl {
        ModuleDecl::Import(import) => declared.extend(import.specifiers.iter().map(|specifier| match specifier {
            ImportSpecifier::Named(named) => named.local.clone(),
            ImportSpecifier::Default(default) => default.local.clone(),
            ImportSpecifier::Namespace(namespace) => namespace.local.clone(),
        })),
        ModuleDecl::ExportDecl(export) => of_decl(&export.decl, declared),
        ModuleDecl::ExportDefaultDecl(export) => match &export.decl {
            DefaultDecl::Class(class) => declared.extend(class.ident.clone()),
            DefaultDecl::Fn(function) => declared.extend(function.ident.clone()),
            DefaultDecl::TsInterfaceDecl(_) => {}
        },
        _ => {}
    }
}

/// The variables that `decl` declares.
pub(crate) fn of_decl(decl: &Decl, declared: &mut Vec<Ident>) {
    match decl {
        Decl::Class(class) => declared.push(class.ident.clone()),
        Decl::Fn(function) => declared.push(function.ident.clone()),
        Decl::Var(var) => of_vars(var, declared),
        Decl::Using(using) => using.decls.iter().for_each(|one| of_pat(&one.name, declared)),
        _ => {}
    }
}

fn of_vars(var: &VarDecl, declared: &mut Vec<Ident>) {
    var.decls.iter().for_each(|one| of_pat(&one.name, declared));
}

fn of_pat(pat: &Pat, declared: &mut Vec<Ident>) {
    match pat {
        Pat::Ident(name) => declared.push(name.id.clone()),
        Pat::Assign(assign) => of_pat(&assign.left, declared),
        Pat::Rest(rest) => of_pat(&rest.arg, declared),
        Pat::Array(array) => array.elems.iter().flatten().for_each(|pat| of_pat(pat, declared)),
        Pat::Object(object) => object.props.iter().for_each(|prop| match prop {
            ObjectPatProp::KeyValue(kv) => of_pat(&kv.value, declared),
            ObjectPatProp::Assign(assign) => declared.push(assign.key.id.clone()),
            ObjectPatProp::Rest(rest) => of_pat(&rest.arg, declared),
        }),
        Pat::Invalid(_) | Pat::Expr(_) => {}
    }
}

/// The variables that a statement declares in the block that it is in.
fn lexical(stmt: &Stmt, declared: &mut Vec<Ident>) {
    match stmt {
        Stmt::Decl(Decl::Var(var)) if var.kind == VarDeclKind::Var => {}
        Stmt::Decl(decl) => of_decl(decl, declared),
        _ => {}
    }
}

/// The variables of `var` in a statement, which are of the function around it.
fn hoisted(stmt: &Stmt, declared: &mut Vec<Ident>) {
    let all = |stmts: &[Stmt], declared: &mut Vec<Ident>| stmts.iter().for_each(|stmt| hoisted(stmt, declared));
    let of_head = |head: &ForHead, declared: &mut Vec<Ident>| match head {
        ForHead::VarDecl(var) if var.kind == VarDeclKind::Var => of_vars(var, declared),
        _ => {}
    };
    match stmt {
        Stmt::Decl(Decl::Var(var)) if var.kind == VarDeclKind::Var => of_vars(var, declared),
        Stmt::Block(block) => all(&block.stmts, declared),
        Stmt::Labeled(labeled) => hoisted(&labeled.body, declared),
        Stmt::If(branch) => {
            hoisted(&branch.cons, declared);
            branch.alt.iter().for_each(|stmt| hoisted(stmt, declared));
        }
        Stmt::Switch(switch) => switch.cases.iter().for_each(|case| all(&case.cons, declared)),
        Stmt::Try(attempt) => {
            all(&attempt.block.stmts, declared);
            attempt.handler.iter().for_each(|handler| all(&handler.body.stmts, declared));
            attempt.finalizer.iter().for_each(|block| all(&block.stmts, declared));
        }
        Stmt::While(looping) => hoisted(&looping.body, declared),
        Stmt::DoWhile(looping) => hoisted(&looping.body, declared),
        Stmt::For(looping) => {
            if let Some(VarDeclOrExpr::VarDecl(var)) = &looping.init
                && var.kind == VarDeclKind::Var
            {
                of_vars(var, declared);
            }
            hoisted(&looping.body, declared);
        }
        Stmt::ForIn(looping) => {
            of_head(&looping.left, declared);
            hoisted(&looping.body, declared);
        }
        Stmt::ForOf(looping) => {
            of_head(&looping.left, declared);
            hoisted(&looping.body, declared);
        }
        _ => {}
    }
}

struct Walk<'n> {
    names: &'n mut dyn Names,
}

impl Walk<'_> {
    fn item(&mut self, item: &mut ModuleItem) {
        let decl = match item {
            ModuleItem::Stmt(stmt) => return self.stmt(stmt),
            ModuleItem::ModuleDecl(decl) => decl,
        };
        match decl {
            ModuleDecl::Import(import) => import.specifiers.iter_mut().for_each(|specifier| match specifier {
                ImportSpecifier::Named(named) => {
                    // The name that the other module exports stays when this one changes.
                    let local = named.local.clone();
                    named.imported.get_or_insert(ModuleExportName::Ident(local));
                    self.names.ident(&mut named.local);
                }
                ImportSpecifier::Default(default) => self.names.ident(&mut default.local),
                ImportSpecifier::Namespace(namespace) => self.names.ident(&mut namespace.local),
            }),
            ModuleDecl::ExportDecl(export) => self.decl(&mut export.decl),
            ModuleDecl::ExportNamed(export) if export.src.is_none() => {
                for specifier in &mut export.specifiers {
                    let ExportSpecifier::Named(named) = specifier else { continue };
                    let ModuleExportName::Ident(name) = &mut named.orig else { continue };
                    let own = name.clone();
                    named.exported.get_or_insert(ModuleExportName::Ident(own));
                    self.names.ident(name);
                }
            }
            ModuleDecl::ExportDefaultExpr(export) => self.expr(&mut export.expr),
            ModuleDecl::ExportDefaultDecl(export) => match &mut export.decl {
                DefaultDecl::Class(class) => {
                    class.ident.iter_mut().for_each(|name| self.names.ident(name));
                    self.class(&mut class.class);
                }
                DefaultDecl::Fn(function) => {
                    function.ident.iter_mut().for_each(|name| self.names.ident(name));
                    self.function(&mut function.function);
                }
                DefaultDecl::TsInterfaceDecl(_) => {}
            },
            _ => {}
        }
    }

    /// The statements of a block, whose variables are of a scope of their own.
    fn block(&mut self, stmts: &mut [Stmt]) {
        self.scope(stmts, Vec::new(), &[]);
    }

    /// The scope of `stmts`, which has the variables `declared` besides theirs. JavaScript lets none of them have the name of
    /// one of `params`, so the scope names those too.
    fn scope(&mut self, stmts: &mut [Stmt], mut declared: Vec<Ident>, params: &[Ident]) {
        for stmt in &*stmts {
            lexical(stmt, &mut declared);
        }
        self.names.open(&declared);
        for param in params {
            self.names.ident(&mut param.clone());
        }
        for stmt in stmts {
            self.stmt(stmt);
        }
        self.names.close();
    }

    /// The body of a function whose parameters are `params`.
    fn body(&mut self, stmts: &mut [Stmt], params: &[Ident]) {
        let mut declared = Vec::new();
        for stmt in &*stmts {
            hoisted(stmt, &mut declared);
        }
        // A `var` with the name of a parameter is that parameter.
        let known: HashSet<&str> = params.iter().map(|param| &*param.sym).collect();
        declared.retain(|name| !known.contains(&*name.sym));
        self.scope(stmts, declared, params);
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::Block(block) => self.block(&mut block.stmts),
            Stmt::Expr(expr) => self.expr(&mut expr.expr),
            Stmt::Decl(decl) => self.decl(decl),
            Stmt::Return(ret) => self.exprs(&mut ret.arg),
            Stmt::Throw(throw) => self.expr(&mut throw.arg),
            Stmt::If(branch) => {
                self.expr(&mut branch.test);
                self.stmt(&mut branch.cons);
                branch.alt.iter_mut().for_each(|stmt| self.stmt(stmt));
            }
            Stmt::Labeled(labeled) => self.stmt(&mut labeled.body),
            Stmt::Switch(switch) => {
                self.expr(&mut switch.discriminant);
                let mut declared = Vec::new();
                switch.cases.iter().flat_map(|case| &case.cons).for_each(|stmt| lexical(stmt, &mut declared));
                self.names.open(&declared);
                for case in &mut switch.cases {
                    self.exprs(&mut case.test);
                    case.cons.iter_mut().for_each(|stmt| self.stmt(stmt));
                }
                self.names.close();
            }
            Stmt::Try(attempt) => {
                self.block(&mut attempt.block.stmts);
                if let Some(handler) = &mut attempt.handler {
                    let mut declared = Vec::new();
                    handler.param.iter().for_each(|param| of_pat(param, &mut declared));
                    self.names.open(&declared);
                    handler.param.iter_mut().for_each(|param| self.pat(param));
                    self.scope(&mut handler.body.stmts, Vec::new(), &declared);
                    self.names.close();
                }
                attempt.finalizer.iter_mut().for_each(|BlockStmt { stmts, .. }| self.block(stmts));
            }
            _ => self.looping(stmt),
        }
    }

    fn looping(&mut self, stmt: &mut Stmt) {
        let mut declared = Vec::new();
        match stmt {
            Stmt::While(looping) => {
                self.expr(&mut looping.test);
                self.stmt(&mut looping.body);
            }
            Stmt::DoWhile(looping) => {
                self.stmt(&mut looping.body);
                self.expr(&mut looping.test);
            }
            Stmt::For(looping) => {
                if let Some(VarDeclOrExpr::VarDecl(var)) = &looping.init
                    && var.kind != VarDeclKind::Var
                {
                    of_vars(var, &mut declared);
                }
                self.names.open(&declared);
                match &mut looping.init {
                    Some(VarDeclOrExpr::VarDecl(var)) => self.vars(var),
                    Some(VarDeclOrExpr::Expr(expr)) => self.expr(expr),
                    Some(VarDeclOrExpr::UsingDecl(_)) | None => {}
                }
                self.exprs(&mut looping.test);
                self.exprs(&mut looping.update);
                self.stmt(&mut looping.body);
                self.names.close();
            }
            Stmt::ForOf(looping) => self.each_value(&mut looping.left, &mut looping.right, &mut looping.body),
            Stmt::ForIn(looping) => self.each_value(&mut looping.left, &mut looping.right, &mut looping.body),
            _ => {}
        }
    }

    fn each_value(&mut self, head: &mut ForHead, of: &mut Expr, body: &mut Stmt) {
        let mut declared = Vec::new();
        if let ForHead::VarDecl(var) = &*head
            && var.kind != VarDeclKind::Var
        {
            of_vars(var, &mut declared);
        }
        self.names.open(&declared);
        // The variables of the head are there already, without a value, when `of` runs.
        self.expr(of);
        match head {
            ForHead::VarDecl(var) => self.vars(var),
            ForHead::Pat(pat) => self.pat(pat),
            ForHead::UsingDecl(_) => {}
        }
        self.stmt(body);
        self.names.close();
    }

    fn vars(&mut self, var: &mut VarDecl) {
        for declarator in &mut var.decls {
            self.pat(&mut declarator.name);
            self.exprs(&mut declarator.init);
        }
    }

    fn decl(&mut self, decl: &mut Decl) {
        match decl {
            Decl::Var(var) => self.vars(var),
            Decl::Fn(function) => {
                self.names.ident(&mut function.ident);
                self.function(&mut function.function);
            }
            Decl::Class(class) => {
                self.names.ident(&mut class.ident);
                self.class(&mut class.class);
            }
            _ => {}
        }
    }

    fn pat(&mut self, pat: &mut Pat) {
        match pat {
            Pat::Ident(name) => self.names.ident(&mut name.id),
            Pat::Assign(assign) => {
                self.pat(&mut assign.left);
                self.expr(&mut assign.right);
            }
            Pat::Rest(rest) => self.pat(&mut rest.arg),
            Pat::Array(array) => self.array_pat(array),
            Pat::Object(object) => self.object_pat(object),
            Pat::Expr(expr) => self.expr(expr),
            Pat::Invalid(_) => {}
        }
    }

    fn array_pat(&mut self, array: &mut ArrayPat) {
        array.elems.iter_mut().flatten().for_each(|pat| self.pat(pat));
    }

    fn object_pat(&mut self, object: &mut ObjectPat) {
        for prop in &mut object.props {
            if let ObjectPatProp::Assign(assign) = prop {
                let key = PropName::Ident(IdentName { span: assign.key.id.span, sym: assign.key.id.sym.clone() });
                let name = Pat::Ident(assign.key.clone());
                let value = match assign.value.take() {
                    Some(right) => {
                        let left = Box::new(name);
                        Pat::Assign(rtc_swc::ast::AssignPat { span: assign.span, left, right })
                    }
                    None => name,
                };
                *prop = ObjectPatProp::KeyValue(KeyValuePatProp { key, value: Box::new(value) });
            }
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    self.key(&mut kv.key);
                    self.pat(&mut kv.value);
                }
                ObjectPatProp::Rest(rest) => self.pat(&mut rest.arg),
                ObjectPatProp::Assign(_) => {}
            }
        }
    }

    fn key(&mut self, key: &mut PropName) {
        if let PropName::Computed(computed) = key {
            self.expr(&mut computed.expr);
        }
    }

    fn function(&mut self, function: &mut Function) {
        let mut params = Vec::new();
        function.params.iter().for_each(|param| of_pat(&param.pat, &mut params));
        self.names.open(&params);
        function.params.iter_mut().for_each(|param| self.pat(&mut param.pat));
        function.body.iter_mut().for_each(|body| self.body(&mut body.stmts, &params));
        self.names.close();
    }

    fn arrow(&mut self, arrow: &mut ArrowExpr) {
        let mut params = Vec::new();
        arrow.params.iter().for_each(|param| of_pat(param, &mut params));
        self.names.open(&params);
        arrow.params.iter_mut().for_each(|param| self.pat(param));
        match arrow.body.as_mut() {
            ArrowFunctionBody::FunctionBody(body) => self.body(&mut body.stmts, &params),
            ArrowFunctionBody::Expr(expr) => self.expr(expr),
        }
        self.names.close();
    }

    fn class(&mut self, class: &mut Class) {
        self.exprs(&mut class.super_class);
        for member in &mut class.body {
            match member {
                ClassMember::Constructor(constructor) => {
                    let mut params = Vec::new();
                    for param in &constructor.params {
                        if let ParamOrTsParamProp::Param(param) = param {
                            of_pat(&param.pat, &mut params);
                        }
                    }
                    self.names.open(&params);
                    for param in &mut constructor.params {
                        if let ParamOrTsParamProp::Param(param) = param {
                            self.pat(&mut param.pat);
                        }
                    }
                    constructor.body.iter_mut().for_each(|body| self.body(&mut body.stmts, &params));
                    self.names.close();
                }
                ClassMember::Method(method) => {
                    self.key(&mut method.key);
                    self.function(&mut method.function);
                }
                ClassMember::PrivateMethod(method) => self.function(&mut method.function),
                ClassMember::ClassProp(prop) => {
                    self.key(&mut prop.key);
                    self.exprs(&mut prop.value);
                }
                ClassMember::PrivateProp(prop) => self.exprs(&mut prop.value),
                ClassMember::StaticBlock(block) => self.body(&mut block.body.stmts, &[]),
                ClassMember::AutoAccessor(accessor) => self.exprs(&mut accessor.value),
                ClassMember::TsIndexSignature(_) | ClassMember::Empty(_) => {}
            }
        }
    }

    fn exprs<'e>(&mut self, exprs: impl IntoIterator<Item = &'e mut Box<Expr>>) {
        exprs.into_iter().for_each(|expr| self.expr(expr));
    }

    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Ident(name) => self.names.ident(name),
            Expr::Paren(e) => self.expr(&mut e.expr),
            Expr::Tpl(template) => self.exprs(&mut template.exprs),
            Expr::TaggedTpl(tagged) => {
                self.expr(&mut tagged.tag);
                self.exprs(&mut tagged.tpl.exprs);
            }
            Expr::Array(array) => self.exprs(array.elems.iter_mut().flatten().map(|e| &mut e.expr)),
            Expr::Object(object) => object.props.iter_mut().for_each(|prop| self.prop(prop)),
            Expr::Member(member) => self.member(&mut member.obj, &mut member.prop),
            Expr::SuperProp(of) => {
                if let SuperProp::Computed(computed) = &mut of.prop {
                    self.expr(&mut computed.expr);
                }
            }
            Expr::Call(call) => {
                if let Callee::Expr(callee) = &mut call.callee {
                    self.expr(callee);
                }
                self.exprs(call.args.iter_mut().map(|arg| &mut arg.expr));
            }
            Expr::New(new) => {
                self.expr(&mut new.callee);
                self.exprs(new.args.iter_mut().flatten().map(|arg| &mut arg.expr));
            }
            Expr::Bin(binary) => self.exprs([&mut binary.left, &mut binary.right]),
            Expr::Unary(unary) => self.expr(&mut unary.arg),
            Expr::Update(update) => self.expr(&mut update.arg),
            Expr::Await(wait) => self.expr(&mut wait.arg),
            Expr::Yield(of) => self.exprs(&mut of.arg),
            Expr::Cond(cond) => self.exprs([&mut cond.test, &mut cond.cons, &mut cond.alt]),
            Expr::Seq(sequence) => self.exprs(&mut sequence.exprs),
            Expr::Assign(assign) => {
                self.target(&mut assign.left);
                self.expr(&mut assign.right);
            }
            _ => self.other(expr),
        }
    }

    fn other(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Arrow(arrow) => self.arrow(arrow),
            Expr::Fn(function) => {
                let own: Vec<Ident> = function.ident.iter().cloned().collect();
                self.names.open(&own);
                function.ident.iter_mut().for_each(|name| self.names.ident(name));
                self.function(&mut function.function);
                self.names.close();
            }
            Expr::Class(class) => {
                let own: Vec<Ident> = class.ident.iter().cloned().collect();
                self.names.open(&own);
                class.ident.iter_mut().for_each(|name| self.names.ident(name));
                self.class(&mut class.class);
                self.names.close();
            }
            Expr::OptChain(chain) => match chain.base.as_mut() {
                OptChainBase::Member(member) => self.member(&mut member.obj, &mut member.prop),
                OptChainBase::Call(call) => {
                    self.expr(&mut call.callee);
                    self.exprs(call.args.iter_mut().map(|arg| &mut arg.expr));
                }
            },
            _ => {}
        }
    }

    fn member(&mut self, object: &mut Expr, prop: &mut MemberProp) {
        self.expr(object);
        if let MemberProp::Computed(computed) = prop {
            self.expr(&mut computed.expr);
        }
    }

    fn target(&mut self, target: &mut AssignTarget) {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Ident(name)) => self.names.ident(&mut name.id),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.member(&mut member.obj, &mut member.prop),
            AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => self.expr(&mut e.expr),
            AssignTarget::Pat(AssignTargetPat::Array(array)) => self.array_pat(array),
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.object_pat(object),
            _ => {}
        }
    }

    fn prop(&mut self, prop: &mut PropOrSpread) {
        let prop = match prop {
            PropOrSpread::Spread(spread) => return self.expr(&mut spread.expr),
            PropOrSpread::Prop(prop) => prop,
        };
        if let Prop::Shorthand(name) = prop.as_ref() {
            let key = PropName::Ident(IdentName { span: name.span, sym: name.sym.clone() });
            **prop = Prop::KeyValue(KeyValueProp { key, value: Box::new(Expr::Ident(name.clone())) });
        }
        match prop.as_mut() {
            Prop::KeyValue(kv) => {
                self.key(&mut kv.key);
                self.expr(&mut kv.value);
            }
            Prop::Method(method) => {
                self.key(&mut method.key);
                self.function(&mut method.function);
            }
            Prop::Getter(getter) => {
                self.key(&mut getter.key);
                self.function(&mut getter.function);
            }
            Prop::Setter(setter) => {
                self.key(&mut setter.key);
                self.function(&mut setter.function);
            }
            Prop::Assign(_) | Prop::Shorthand(_) => {}
        }
    }
}
