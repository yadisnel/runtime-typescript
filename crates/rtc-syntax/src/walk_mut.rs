//! A walk that changes the expressions of a module: each expression that runs is given to a function, its
//! parts before it. Types hold nothing that runs, so the walk leaves them out.

use rtc_swc::ast::{
    ArrayPat, ArrowFunctionBody, AssignTarget, AssignTargetPat, Callee, Class, ClassMember, Constructor, Decl,
    DefaultDecl, Expr, ForHead, Function, Ident, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXExpr,
    Key, MemberProp, Module, ModuleDecl, ModuleItem, ObjectPat, ObjectPatProp, OptChainBase, ParamOrTsParamProp, Pat,
    PrivateName, Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, SuperProp, TsNamespaceBody, TsParamPropParam,
    VarDeclOrExpr, VarDeclarator,
};

/// What changes a module as it is walked.
pub trait Change {
    /// Changes an expression, whose parts are changed.
    fn expr(&mut self, expr: &mut Expr);

    /// Changes a declaration, whose parts are changed, and gives the statements to add after it.
    fn decl(&mut self, _decl: &mut Decl) -> Vec<Stmt> {
        Vec::new()
    }

    /// Changes a statement of a list before its parts.
    fn before_statement(&mut self, _stmt: &mut Stmt) {}

    /// Starts the members of a class, called `name` where it is declared.
    fn enter_class(&mut self, _name: Option<&Ident>, _class: &Class) {}

    /// Ends the members of the class entered last.
    fn leave_class(&mut self) {}

    /// Changes a private name, where a class declares it or where it is used.
    fn private_name(&mut self, _name: &mut PrivateName) {}

    /// Changes a list of statements, whose parts are changed.
    fn statements(&mut self, _stmts: &mut Vec<Stmt>) {}

    /// Changes a pattern that is no assignment, whose parts are changed.
    fn pat(&mut self, _pat: &mut Pat) {}

    /// Changes a function that is no arrow, whose parts are changed.
    fn function(&mut self, _function: &mut Function) {}

    /// Changes a class, whose parts are changed.
    fn class(&mut self, _class: &mut Class) {}
}

/// The change of each expression alone.
struct Each<'f>(&'f mut dyn FnMut(&mut Expr));

impl Change for Each<'_> {
    fn expr(&mut self, expr: &mut Expr) {
        (self.0)(expr);
    }
}

/// Gives each expression and each declaration of `module` to `change`, their parts before them.
pub fn change_module(module: &mut Module, change: &mut dyn Change) {
    Walk { change }.items(&mut module.body);
}

/// Gives each expression of `module` to `change`, the parts of an expression before it.
pub fn change_expressions(module: &mut Module, change: &mut dyn FnMut(&mut Expr)) {
    change_module(module, &mut Each(change));
}

/// Gives each expression and each declaration of `expr` to `change`, their parts before them, and `expr` last.
pub fn change_within(expr: &mut Expr, change: &mut dyn Change) {
    Walk { change }.expr(expr);
}

/// Gives `expr` to `change`, its parts before it.
pub fn change_expression(expr: &mut Expr, change: &mut dyn FnMut(&mut Expr)) {
    Walk { change: &mut Each(change) }.expr(expr);
}

struct Walk<'f> {
    change: &'f mut dyn Change,
}

impl Walk<'_> {
    fn items(&mut self, items: &mut Vec<ModuleItem>) {
        for mut item in std::mem::take(items) {
            if let ModuleItem::Stmt(stmt) = &mut item {
                self.change.before_statement(stmt);
            }
            let after = match &mut item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => self.decl(decl),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.decl(&mut export.decl),
                item => {
                    self.item(item);
                    Vec::new()
                }
            };
            items.push(item);
            items.extend(after.into_iter().map(ModuleItem::Stmt));
        }
    }

    /// An item that is no declaration of names.
    fn item(&mut self, item: &mut ModuleItem) {
        match item {
            ModuleItem::Stmt(stmt) => self.stmt(stmt),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => self.expr(&mut export.expr),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &mut export.decl {
                DefaultDecl::Class(class) => self.class(class.ident.as_ref(), &mut class.class),
                DefaultDecl::Fn(function) => self.function(&mut function.function),
                DefaultDecl::TsInterfaceDecl(_) => {}
            },
            ModuleItem::ModuleDecl(ModuleDecl::TsExportAssignment(export)) => self.expr(&mut export.expr),
            ModuleItem::ModuleDecl(_) => {}
        }
    }

    fn stmts(&mut self, stmts: &mut Vec<Stmt>) {
        for mut stmt in std::mem::take(stmts) {
            self.change.before_statement(&mut stmt);
            let after = if let Stmt::Decl(decl) = &mut stmt {
                self.decl(decl)
            } else {
                self.stmt(&mut stmt);
                Vec::new()
            };
            stmts.push(stmt);
            stmts.extend(after);
        }
        self.change.statements(stmts);
    }

    fn stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::Block(block) => self.stmts(&mut block.stmts),
            Stmt::Expr(expr) => self.expr(&mut expr.expr),
            // The body of a label, which may only be a function.
            Stmt::Decl(decl) => drop(self.decl(decl)),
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
                for case in &mut switch.cases {
                    self.exprs(&mut case.test);
                    self.stmts(&mut case.cons);
                }
            }
            Stmt::Try(attempt) => {
                self.stmts(&mut attempt.block.stmts);
                if let Some(handler) = &mut attempt.handler {
                    handler.param.iter_mut().for_each(|param| self.pat(param));
                    self.stmts(&mut handler.body.stmts);
                }
                attempt.finalizer.iter_mut().for_each(|block| self.stmts(&mut block.stmts));
            }
            Stmt::With(with) => {
                self.expr(&mut with.obj);
                self.stmt(&mut with.body);
            }
            _ => self.looping(stmt),
        }
    }

    fn looping(&mut self, stmt: &mut Stmt) {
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
                match &mut looping.init {
                    Some(VarDeclOrExpr::VarDecl(var)) => self.declarators(&mut var.decls),
                    Some(VarDeclOrExpr::UsingDecl(using)) => self.declarators(&mut using.decls),
                    Some(VarDeclOrExpr::Expr(expr)) => self.expr(expr),
                    None => {}
                }
                self.exprs(&mut looping.test);
                self.exprs(&mut looping.update);
                self.stmt(&mut looping.body);
            }
            Stmt::ForOf(looping) => {
                self.head(&mut looping.left);
                self.expr(&mut looping.right);
                self.stmt(&mut looping.body);
            }
            Stmt::ForIn(looping) => {
                self.head(&mut looping.left);
                self.expr(&mut looping.right);
                self.stmt(&mut looping.body);
            }
            _ => {}
        }
    }

    fn head(&mut self, head: &mut ForHead) {
        match head {
            ForHead::VarDecl(var) => self.declarators(&mut var.decls),
            ForHead::Pat(pat) => self.pat(pat),
            ForHead::UsingDecl(using) => self.declarators(&mut using.decls),
        }
    }

    fn declarators(&mut self, declarators: &mut [VarDeclarator]) {
        for declarator in declarators {
            self.pat(&mut declarator.name);
            self.exprs(&mut declarator.init);
        }
    }

    fn decl(&mut self, decl: &mut Decl) -> Vec<Stmt> {
        self.decl_parts(decl);
        self.change.decl(decl)
    }

    fn decl_parts(&mut self, decl: &mut Decl) {
        match decl {
            Decl::Var(var) => self.declarators(&mut var.decls),
            Decl::Using(using) => self.declarators(&mut using.decls),
            Decl::Fn(function) => self.function(&mut function.function),
            Decl::Class(class) => self.class(Some(&class.ident), &mut class.class),
            Decl::TsEnum(e) => e.members.iter_mut().for_each(|member| self.exprs(&mut member.init)),
            Decl::TsModule(module) => {
                let mut body = module.body.as_mut();
                while let Some(TsNamespaceBody::TsNamespaceDecl(inner)) = body {
                    body = Some(&mut inner.body);
                }
                if let Some(TsNamespaceBody::TsModuleBlock(block)) = body {
                    self.items(&mut block.body);
                }
            }
            Decl::TsTypeAlias(_) | Decl::TsInterface(_) => {}
        }
    }

    fn pat(&mut self, pat: &mut Pat) {
        match pat {
            Pat::Assign(assign) => {
                self.pat(&mut assign.left);
                self.expr(&mut assign.right);
            }
            Pat::Array(array) => self.array_pat(array),
            Pat::Object(object) => self.object_pat(object),
            Pat::Rest(rest) => self.pat(&mut rest.arg),
            Pat::Expr(expr) => self.expr(expr),
            Pat::Ident(_) | Pat::Invalid(_) => {}
        }
        self.change.pat(pat);
    }

    fn array_pat(&mut self, array: &mut ArrayPat) {
        array.elems.iter_mut().flatten().for_each(|pat| self.pat(pat));
    }

    fn object_pat(&mut self, object: &mut ObjectPat) {
        for prop in &mut object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    self.key(&mut kv.key);
                    self.pat(&mut kv.value);
                }
                ObjectPatProp::Assign(assign) => self.exprs(&mut assign.value),
                ObjectPatProp::Rest(rest) => self.pat(&mut rest.arg),
            }
        }
    }

    fn key(&mut self, key: &mut PropName) {
        if let PropName::Computed(computed) = key {
            self.expr(&mut computed.expr);
        }
    }

    fn function(&mut self, function: &mut Function) {
        for param in &mut function.params {
            param.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
            self.pat(&mut param.pat);
        }
        function.body.iter_mut().for_each(|body| self.stmts(&mut body.stmts));
        self.change.function(function);
    }

    fn class(&mut self, name: Option<&Ident>, class: &mut Class) {
        class.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
        self.exprs(&mut class.super_class);
        self.change.enter_class(name, class);
        for member in &mut class.body {
            match member {
                ClassMember::Constructor(constructor) => self.constructor(constructor),
                ClassMember::Method(method) => {
                    self.key(&mut method.key);
                    self.function(&mut method.function);
                }
                ClassMember::PrivateMethod(method) => {
                    self.change.private_name(&mut method.key);
                    self.function(&mut method.function);
                }
                ClassMember::ClassProp(prop) => {
                    self.key(&mut prop.key);
                    prop.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
                    self.exprs(&mut prop.value);
                }
                ClassMember::PrivateProp(prop) => {
                    self.change.private_name(&mut prop.key);
                    prop.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
                    self.exprs(&mut prop.value);
                }
                ClassMember::StaticBlock(block) => self.stmts(&mut block.body.stmts),
                ClassMember::AutoAccessor(accessor) => {
                    if let Key::Private(name) = &mut accessor.key {
                        self.change.private_name(name);
                    }
                    self.exprs(&mut accessor.value);
                }
                ClassMember::TsIndexSignature(_) | ClassMember::Empty(_) => {}
            }
        }
        self.change.leave_class();
        self.change.class(class);
    }

    fn constructor(&mut self, constructor: &mut Constructor) {
        for param in &mut constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => {
                    param.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
                    self.pat(&mut param.pat);
                }
                ParamOrTsParamProp::TsParamProp(prop) => {
                    prop.decorators.iter_mut().for_each(|decorator| self.expr(&mut decorator.expr));
                    if let TsParamPropParam::Assign(assign) = &mut prop.param {
                        self.pat(&mut assign.left);
                        self.expr(&mut assign.right);
                    }
                }
            }
        }
        constructor.body.iter_mut().for_each(|body| self.stmts(&mut body.stmts));
    }

    fn exprs<'e>(&mut self, exprs: impl IntoIterator<Item = &'e mut Box<Expr>>) {
        exprs.into_iter().for_each(|expr| self.expr(expr));
    }

    fn expr(&mut self, expr: &mut Expr) {
        self.parts(expr);
        self.change.expr(expr);
    }

    /// The parts of an expression.
    fn parts(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Paren(e) => self.expr(&mut e.expr),
            Expr::Tpl(t) => self.exprs(&mut t.exprs),
            Expr::TaggedTpl(t) => {
                self.expr(&mut t.tag);
                self.exprs(&mut t.tpl.exprs);
            }
            Expr::Array(a) => self.exprs(a.elems.iter_mut().flatten().map(|e| &mut e.expr)),
            Expr::Object(o) => o.props.iter_mut().for_each(|prop| self.object_prop(prop)),
            Expr::Member(m) => self.member(&mut m.obj, &mut m.prop),
            Expr::SuperProp(s) => {
                if let SuperProp::Computed(computed) = &mut s.prop {
                    self.expr(&mut computed.expr);
                }
            }
            Expr::Call(c) => {
                if let Callee::Expr(callee) = &mut c.callee {
                    self.expr(callee);
                }
                self.exprs(c.args.iter_mut().map(|a| &mut a.expr));
            }
            Expr::New(n) => {
                self.expr(&mut n.callee);
                self.exprs(n.args.iter_mut().flatten().map(|a| &mut a.expr));
            }
            Expr::Bin(b) => self.exprs([&mut b.left, &mut b.right]),
            Expr::Unary(u) => self.expr(&mut u.arg),
            Expr::Update(u) => self.expr(&mut u.arg),
            Expr::Await(a) => self.expr(&mut a.arg),
            Expr::Yield(y) => self.exprs(&mut y.arg),
            Expr::Assign(a) => {
                self.assign_target(&mut a.left);
                self.expr(&mut a.right);
            }
            Expr::Cond(c) => self.exprs([&mut c.test, &mut c.cons, &mut c.alt]),
            Expr::Seq(s) => self.exprs(&mut s.exprs),
            _ => self.other_parts(expr),
        }
    }

    /// The parts of functions, classes, assertions, JSX and optional chains.
    fn other_parts(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Arrow(a) => {
                a.params.iter_mut().for_each(|param| self.pat(param));
                match a.body.as_mut() {
                    ArrowFunctionBody::FunctionBody(block) => self.stmts(&mut block.stmts),
                    ArrowFunctionBody::Expr(e) => self.expr(e),
                }
            }
            Expr::Fn(f) => self.function(&mut f.function),
            Expr::PrivateName(name) => self.change.private_name(name),
            Expr::Class(c) => self.class(c.ident.as_ref(), &mut c.class),
            Expr::TsAs(e) => self.expr(&mut e.expr),
            Expr::TsTypeAssertion(e) => self.expr(&mut e.expr),
            Expr::TsSatisfies(e) => self.expr(&mut e.expr),
            Expr::TsNonNull(e) => self.expr(&mut e.expr),
            Expr::TsConstAssertion(e) => self.expr(&mut e.expr),
            Expr::TsInstantiation(e) => self.expr(&mut e.expr),
            Expr::JSXElement(element) => self.jsx(element),
            Expr::JSXFragment(fragment) => self.jsx_children(&mut fragment.children),
            Expr::OptChain(chain) => match chain.base.as_mut() {
                OptChainBase::Member(m) => self.member(&mut m.obj, &mut m.prop),
                OptChainBase::Call(c) => {
                    self.expr(&mut c.callee);
                    self.exprs(c.args.iter_mut().map(|a| &mut a.expr));
                }
            },
            _ => {}
        }
    }

    fn assign_target(&mut self, target: &mut AssignTarget) {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Member(m)) => self.member(&mut m.obj, &mut m.prop),
            AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => self.expr(&mut e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsAs(e)) => self.expr(&mut e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(e)) => self.expr(&mut e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsSatisfies(e)) => self.expr(&mut e.expr),
            AssignTarget::Pat(AssignTargetPat::Array(array)) => self.array_pat(array),
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.object_pat(object),
            _ => {}
        }
    }

    fn member(&mut self, obj: &mut Expr, prop: &mut MemberProp) {
        self.expr(obj);
        match prop {
            MemberProp::Computed(computed) => self.expr(&mut computed.expr),
            MemberProp::PrivateName(name) => self.change.private_name(name),
            MemberProp::Ident(_) => {}
        }
    }

    fn object_prop(&mut self, prop: &mut PropOrSpread) {
        let prop = match prop {
            PropOrSpread::Spread(spread) => return self.expr(&mut spread.expr),
            PropOrSpread::Prop(prop) => prop,
        };
        match prop.as_mut() {
            Prop::KeyValue(kv) => {
                self.key(&mut kv.key);
                self.expr(&mut kv.value);
            }
            Prop::Assign(assign) => self.expr(&mut assign.value),
            Prop::Method(m) => {
                self.key(&mut m.key);
                self.function(&mut m.function);
            }
            Prop::Getter(g) => {
                self.key(&mut g.key);
                self.function(&mut g.function);
            }
            Prop::Setter(s) => {
                self.key(&mut s.key);
                self.function(&mut s.function);
            }
            Prop::Shorthand(_) => {}
        }
    }

    fn jsx(&mut self, element: &mut JSXElement) {
        for attr in &mut element.opening.attrs {
            match attr {
                JSXAttrOrSpread::SpreadElement(spread) => self.expr(&mut spread.expr),
                JSXAttrOrSpread::JSXAttr(attr) => match &mut attr.value {
                    Some(JSXAttrValue::JSXExprContainer(container)) => self.jsx_expr(&mut container.expr),
                    Some(JSXAttrValue::JSXElement(element)) => self.jsx(element),
                    Some(JSXAttrValue::JSXFragment(fragment)) => self.jsx_children(&mut fragment.children),
                    Some(JSXAttrValue::Str(_)) | None => {}
                },
            }
        }
        self.jsx_children(&mut element.children);
    }

    fn jsx_children(&mut self, children: &mut [JSXElementChild]) {
        for child in children {
            match child {
                JSXElementChild::JSXText(_) => {}
                JSXElementChild::JSXExprContainer(container) => self.jsx_expr(&mut container.expr),
                JSXElementChild::JSXSpreadChild(spread) => self.expr(&mut spread.expr),
                JSXElementChild::JSXElement(element) => self.jsx(element),
                JSXElementChild::JSXFragment(fragment) => self.jsx_children(&mut fragment.children),
            }
        }
    }

    fn jsx_expr(&mut self, expr: &mut JSXExpr) {
        if let JSXExpr::Expr(expr) = expr {
            self.expr(expr);
        }
    }
}
