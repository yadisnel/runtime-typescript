//! A walk over the syntax tree of a module (007 T011): a [`Visit`] implementation overrides the hooks it needs and
//! calls the `walk_*` function of a hook to go on into its children. The strict-mode rules and the tests of the
//! typed IR walk modules with it.

use rtc_swc::ast::{
    ArrayPat, ArrowFunctionBody, AssignTarget, AssignTargetPat, Callee, Class, ClassMember, Decl, DefaultDecl, Expr,
    ForHead, Function, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementChild, JSXExpr, MemberProp, Module,
    ModuleDecl, ModuleItem, ObjectPat, ObjectPatProp, OptChainBase, ParamOrTsParamProp, Pat, Prop, PropName,
    PropOrSpread, SimpleAssignTarget, Stmt, TsFnOrConstructorType, TsFnParam, TsImportType, TsInterfaceDecl, TsLit,
    TsNamespaceBody, TsParamPropParam, TsType, TsTypeElement, TsTypeParamDecl, TsTypeParamInstantiation,
    TsTypeQueryExpr, TsUnionOrIntersectionType, UsingDecl, VarDecl, VarDeclOrExpr,
};

/// The hooks of a walk; each one's default goes on into the node's children.
pub trait Visit<'a> {
    /// `import("…")` in a type, alone or after `typeof`.
    fn import_type(&mut self, import: &'a TsImportType) {
        type_args(self, import.type_args.as_deref());
    }
    /// A module item.
    fn item(&mut self, item: &'a ModuleItem) {
        walk_item(self, item);
    }
    /// A statement.
    fn stmt(&mut self, stmt: &'a Stmt) {
        walk_stmt(self, stmt);
    }
    /// The statements of a block or of the body of a function, which share a scope.
    fn statements(&mut self, stmts: &'a [Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }
    /// A declaration.
    fn decl(&mut self, decl: &'a Decl) {
        walk_decl(self, decl);
    }
    /// An expression.
    fn expr(&mut self, expr: &'a Expr) {
        walk_expr(self, expr);
    }
    /// A binding pattern.
    fn pat(&mut self, pat: &'a Pat) {
        walk_pat(self, pat);
    }
    /// A function: declaration, expression, method, getter or setter.
    fn function(&mut self, function: &'a Function) {
        walk_function(self, function);
    }
    /// A class, declared or as an expression.
    fn class(&mut self, class: &'a Class) {
        walk_class(self, class);
    }
    /// A JSX element.
    fn jsx(&mut self, element: &'a JSXElement) {
        walk_jsx(self, element);
    }
    /// A type.
    fn ts_type(&mut self, ty: &'a TsType) {
        walk_type(self, ty);
    }
    /// A constructor.
    fn constructor(&mut self, constructor: &'a rtc_swc::ast::Constructor) {
        walk_constructor(self, constructor);
    }
    /// A member of a type literal or an interface.
    fn type_element(&mut self, member: &'a TsTypeElement) {
        walk_type_element(self, member);
    }
    /// A list of type parameters.
    fn type_params(&mut self, params: &'a TsTypeParamDecl) {
        walk_type_params(self, params);
    }
}

/// Walks every item of a module.
pub fn walk_module<'a, V: Visit<'a> + ?Sized>(v: &mut V, module: &'a Module) {
    for item in &module.body {
        v.item(item);
    }
}

/// The children of a module item.
pub fn walk_item<'a, V: Visit<'a> + ?Sized>(v: &mut V, item: &'a ModuleItem) {
    match item {
        ModuleItem::Stmt(stmt) => v.stmt(stmt),
        ModuleItem::ModuleDecl(decl) => match decl {
            ModuleDecl::ExportDecl(export) => v.decl(&export.decl),
            ModuleDecl::ExportDefaultExpr(export) => v.expr(&export.expr),
            ModuleDecl::ExportDefaultDecl(export) => match &export.decl {
                DefaultDecl::Class(class) => v.class(&class.class),
                DefaultDecl::Fn(function) => v.function(&function.function),
                DefaultDecl::TsInterfaceDecl(interface) => walk_interface(v, interface),
            },
            ModuleDecl::TsExportAssignment(export) => v.expr(&export.expr),
            _ => {}
        },
    }
}

/// The children of a statement.
pub fn walk_stmt<'a, V: Visit<'a> + ?Sized>(v: &mut V, stmt: &'a Stmt) {
    match stmt {
        Stmt::Block(block) => v.statements(&block.stmts),
        Stmt::Expr(expr) => v.expr(&expr.expr),
        Stmt::Decl(decl) => v.decl(decl),
        Stmt::Return(ret) => ret.arg.iter().for_each(|e| v.expr(e)),
        Stmt::Throw(throw) => v.expr(&throw.arg),
        Stmt::If(branch) => {
            v.expr(&branch.test);
            v.stmt(&branch.cons);
            branch.alt.iter().for_each(|s| v.stmt(s));
        }
        Stmt::Labeled(labeled) => v.stmt(&labeled.body),
        Stmt::Switch(switch) => {
            v.expr(&switch.discriminant);
            for case in &switch.cases {
                case.test.iter().for_each(|e| v.expr(e));
                case.cons.iter().for_each(|s| v.stmt(s));
            }
        }
        Stmt::Try(attempt) => {
            v.statements(&attempt.block.stmts);
            if let Some(handler) = &attempt.handler {
                handler.param.iter().for_each(|p| v.pat(p));
                v.statements(&handler.body.stmts);
            }
            if let Some(finalizer) = &attempt.finalizer {
                v.statements(&finalizer.stmts);
            }
        }
        Stmt::With(with) => {
            v.expr(&with.obj);
            v.stmt(&with.body);
        }
        _ => walk_loop(v, stmt),
    }
}

/// The children of a loop statement.
fn walk_loop<'a, V: Visit<'a> + ?Sized>(v: &mut V, stmt: &'a Stmt) {
    match stmt {
        Stmt::While(looping) => {
            v.expr(&looping.test);
            v.stmt(&looping.body);
        }
        Stmt::DoWhile(looping) => {
            v.stmt(&looping.body);
            v.expr(&looping.test);
        }
        Stmt::For(looping) => {
            match &looping.init {
                Some(VarDeclOrExpr::VarDecl(var)) => walk_var(v, var),
                Some(VarDeclOrExpr::UsingDecl(using)) => walk_using(v, using),
                Some(VarDeclOrExpr::Expr(e)) => v.expr(e),
                None => {}
            }
            looping.test.iter().chain(&looping.update).for_each(|e| v.expr(e));
            v.stmt(&looping.body);
        }
        Stmt::ForOf(looping) => {
            head(v, &looping.left);
            v.expr(&looping.right);
            v.stmt(&looping.body);
        }
        Stmt::ForIn(looping) => {
            head(v, &looping.left);
            v.expr(&looping.right);
            v.stmt(&looping.body);
        }
        _ => {}
    }
}

fn head<'a, V: Visit<'a> + ?Sized>(v: &mut V, head: &'a ForHead) {
    match head {
        ForHead::VarDecl(var) => walk_var(v, var),
        ForHead::Pat(pat) => v.pat(pat),
        ForHead::UsingDecl(using) => walk_using(v, using),
    }
}

fn walk_using<'a, V: Visit<'a> + ?Sized>(v: &mut V, using: &'a UsingDecl) {
    for declarator in &using.decls {
        v.pat(&declarator.name);
        declarator.init.iter().for_each(|e| v.expr(e));
    }
}

/// The children of a declaration.
pub fn walk_decl<'a, V: Visit<'a> + ?Sized>(v: &mut V, decl: &'a Decl) {
    match decl {
        Decl::Var(var) => walk_var(v, var),
        Decl::Fn(f) => v.function(&f.function),
        Decl::Class(c) => v.class(&c.class),
        Decl::TsTypeAlias(alias) => {
            type_params(v, alias.type_params.as_deref());
            v.ts_type(&alias.type_ann);
        }
        Decl::TsInterface(interface) => walk_interface(v, interface),
        Decl::TsEnum(e) => e.members.iter().filter_map(|m| m.init.as_deref()).for_each(|i| v.expr(i)),
        Decl::TsModule(module) => {
            let mut body = module.body.as_ref();
            while let Some(next) = body {
                match next {
                    TsNamespaceBody::TsModuleBlock(block) => {
                        block.body.iter().for_each(|item| v.item(item));
                        body = None;
                    }
                    TsNamespaceBody::TsNamespaceDecl(inner) => body = Some(&inner.body),
                }
            }
        }
        Decl::Using(using) => using.decls.iter().for_each(|d| {
            v.pat(&d.name);
            d.init.iter().for_each(|e| v.expr(e));
        }),
    }
}

fn walk_var<'a, V: Visit<'a> + ?Sized>(v: &mut V, var: &'a VarDecl) {
    for declarator in &var.decls {
        v.pat(&declarator.name);
        declarator.init.iter().for_each(|e| v.expr(e));
    }
}

/// The children of a binding pattern, its annotation included.
pub fn walk_pat<'a, V: Visit<'a> + ?Sized>(v: &mut V, pat: &'a Pat) {
    match pat {
        Pat::Ident(binding) => binding.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann)),
        Pat::Assign(assign) => {
            v.pat(&assign.left);
            v.expr(&assign.right);
        }
        Pat::Array(array) => array_pat(v, array),
        Pat::Object(object) => object_pat(v, object),
        Pat::Rest(rest) => {
            v.pat(&rest.arg);
            rest.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
        }
        Pat::Expr(expr) => v.expr(expr),
        Pat::Invalid(_) => {}
    }
}

fn array_pat<'a, V: Visit<'a> + ?Sized>(v: &mut V, array: &'a ArrayPat) {
    array.elems.iter().flatten().for_each(|p| v.pat(p));
    array.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
}

fn object_pat<'a, V: Visit<'a> + ?Sized>(v: &mut V, object: &'a ObjectPat) {
    for prop in &object.props {
        match prop {
            ObjectPatProp::KeyValue(kv) => {
                if let PropName::Computed(computed) = &kv.key {
                    v.expr(&computed.expr);
                }
                v.pat(&kv.value);
            }
            ObjectPatProp::Assign(assign) => assign.value.iter().for_each(|e| v.expr(e)),
            ObjectPatProp::Rest(rest) => v.pat(&rest.arg),
        }
    }
    object.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
}

/// The children of a function: its parameters, its return type and its body.
pub fn walk_function<'a, V: Visit<'a> + ?Sized>(v: &mut V, function: &'a Function) {
    type_params(v, function.type_params.as_deref());
    function.this_param.iter().filter_map(|this| this.type_ann.as_ref()).for_each(|t| v.ts_type(&t.type_ann));
    for param in &function.params {
        param.decorators.iter().for_each(|d| v.expr(&d.expr));
        v.pat(&param.pat);
    }
    function.return_type.iter().for_each(|t| v.ts_type(&t.type_ann));
    if let Some(body) = &function.body {
        v.statements(&body.stmts);
    }
}

/// The type parameters, the parents and the members of an interface.
fn walk_interface<'a, V: Visit<'a> + ?Sized>(v: &mut V, interface: &'a TsInterfaceDecl) {
    type_params(v, interface.type_params.as_deref());
    interface.extends.iter().for_each(|parent| type_args(v, parent.type_args.as_deref()));
    members(v, &interface.body.body);
}

/// The children of a class: its decorators, its parent, and its members.
pub fn walk_class<'a, V: Visit<'a> + ?Sized>(v: &mut V, class: &'a Class) {
    class.decorators.iter().for_each(|d| v.expr(&d.expr));
    type_params(v, class.type_params.as_deref());
    class.super_class.iter().for_each(|e| v.expr(e));
    type_args(v, class.super_type_params.as_deref());
    class.implements.iter().for_each(|parent| type_args(v, parent.type_args.as_deref()));
    for member in &class.body {
        match member {
            ClassMember::Constructor(constructor) => v.constructor(constructor),
            ClassMember::Method(method) => v.function(&method.function),
            ClassMember::PrivateMethod(method) => v.function(&method.function),
            ClassMember::ClassProp(prop) => {
                prop.decorators.iter().for_each(|d| v.expr(&d.expr));
                prop.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
                prop.value.iter().for_each(|e| v.expr(e));
            }
            ClassMember::PrivateProp(prop) => {
                prop.decorators.iter().for_each(|d| v.expr(&d.expr));
                prop.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
                prop.value.iter().for_each(|e| v.expr(e));
            }
            ClassMember::StaticBlock(block) => v.statements(&block.body.stmts),
            ClassMember::TsIndexSignature(signature) => {
                signature.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
            }
            ClassMember::AutoAccessor(accessor) => {
                accessor.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
                accessor.value.iter().for_each(|e| v.expr(e));
            }
            ClassMember::Empty(_) => {}
        }
    }
}

/// The parameters, parameter properties included, and the body of a constructor.
pub fn walk_constructor<'a, V: Visit<'a> + ?Sized>(v: &mut V, constructor: &'a rtc_swc::ast::Constructor) {
    for param in &constructor.params {
        match param {
            ParamOrTsParamProp::Param(param) => {
                param.decorators.iter().for_each(|d| v.expr(&d.expr));
                v.pat(&param.pat);
            }
            ParamOrTsParamProp::TsParamProp(prop) => {
                prop.decorators.iter().for_each(|d| v.expr(&d.expr));
                match &prop.param {
                    TsParamPropParam::Ident(binding) => {
                        binding.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann));
                    }
                    TsParamPropParam::Assign(assign) => {
                        v.pat(&assign.left);
                        v.expr(&assign.right);
                    }
                }
            }
        }
    }
    if let Some(body) = &constructor.body {
        v.statements(&body.stmts);
    }
}

/// The children of an expression.
pub fn walk_expr<'a, V: Visit<'a> + ?Sized>(v: &mut V, expr: &'a Expr) {
    match expr {
        Expr::Paren(e) => v.expr(&e.expr),
        Expr::Tpl(t) => t.exprs.iter().for_each(|e| v.expr(e)),
        Expr::TaggedTpl(t) => {
            v.expr(&t.tag);
            type_args(v, t.type_params.as_deref());
            t.tpl.exprs.iter().for_each(|e| v.expr(e));
        }
        Expr::Array(a) => a.elems.iter().flatten().for_each(|e| v.expr(&e.expr)),
        Expr::Object(o) => o.props.iter().for_each(|p| object_prop(v, p)),
        Expr::Member(m) => member(v, &m.obj, &m.prop),
        Expr::SuperProp(s) => {
            if let rtc_swc::ast::SuperProp::Computed(computed) = &s.prop {
                v.expr(&computed.expr);
            }
        }
        Expr::Call(c) => {
            if let Callee::Expr(callee) = &c.callee {
                v.expr(callee);
            }
            type_args(v, c.type_args.as_deref());
            c.args.iter().for_each(|a| v.expr(&a.expr));
        }
        Expr::New(n) => {
            v.expr(&n.callee);
            type_args(v, n.type_args.as_deref());
            n.args.iter().flatten().for_each(|a| v.expr(&a.expr));
        }
        Expr::Bin(b) => {
            v.expr(&b.left);
            v.expr(&b.right);
        }
        Expr::Unary(u) => v.expr(&u.arg),
        Expr::Update(u) => v.expr(&u.arg),
        Expr::Await(a) => v.expr(&a.arg),
        Expr::Yield(y) => y.arg.iter().for_each(|e| v.expr(e)),
        Expr::Assign(a) => {
            assign_target(v, &a.left);
            v.expr(&a.right);
        }
        Expr::Cond(c) => [&c.test, &c.cons, &c.alt].into_iter().for_each(|e| v.expr(e)),
        Expr::Seq(s) => s.exprs.iter().for_each(|e| v.expr(e)),
        _ => walk_other_expr(v, expr),
    }
}

/// The children of functions, classes, assertions, optional chains and dynamic imports.
fn walk_other_expr<'a, V: Visit<'a> + ?Sized>(v: &mut V, expr: &'a Expr) {
    match expr {
        Expr::Arrow(a) => {
            type_params(v, a.type_params.as_deref());
            a.params.iter().for_each(|p| v.pat(p));
            a.return_type.iter().for_each(|t| v.ts_type(&t.type_ann));
            match a.body.as_ref() {
                ArrowFunctionBody::FunctionBody(block) => v.statements(&block.stmts),
                ArrowFunctionBody::Expr(e) => v.expr(e),
            }
        }
        Expr::Fn(f) => v.function(&f.function),
        Expr::Class(c) => v.class(&c.class),
        Expr::TsAs(e) => {
            v.expr(&e.expr);
            v.ts_type(&e.type_ann);
        }
        Expr::TsTypeAssertion(e) => {
            v.expr(&e.expr);
            v.ts_type(&e.type_ann);
        }
        Expr::TsSatisfies(e) => {
            v.expr(&e.expr);
            v.ts_type(&e.type_ann);
        }
        Expr::TsNonNull(e) => v.expr(&e.expr),
        Expr::JSXElement(element) => v.jsx(element),
        Expr::JSXFragment(fragment) => jsx_children(v, &fragment.children),
        Expr::TsConstAssertion(e) => v.expr(&e.expr),
        Expr::TsInstantiation(e) => {
            v.expr(&e.expr);
            e.type_args.params.iter().for_each(|t| v.ts_type(t));
        }
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(m) => member(v, &m.obj, &m.prop),
            OptChainBase::Call(c) => {
                v.expr(&c.callee);
                type_args(v, c.type_args.as_deref());
                c.args.iter().for_each(|a| v.expr(&a.expr));
            }
        },
        _ => {}
    }
}

/// The parts of the target of an assignment that are expressions.
pub fn assign_target<'a, V: Visit<'a> + ?Sized>(v: &mut V, target: &'a AssignTarget) {
    match target {
        AssignTarget::Simple(SimpleAssignTarget::Member(m)) => member(v, &m.obj, &m.prop),
        AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => v.expr(&e.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsAs(e)) => v.expr(&e.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsNonNull(e)) => v.expr(&e.expr),
        AssignTarget::Simple(SimpleAssignTarget::TsSatisfies(e)) => v.expr(&e.expr),
        AssignTarget::Pat(AssignTargetPat::Array(array)) => array_pat(v, array),
        AssignTarget::Pat(AssignTargetPat::Object(object)) => object_pat(v, object),
        _ => {}
    }
}

/// The type arguments of a JSX element, and the expressions of its attributes and its children.
pub fn walk_jsx<'a, V: Visit<'a> + ?Sized>(v: &mut V, element: &'a JSXElement) {
    type_args(v, element.opening.type_args.as_deref());
    for attr in &element.opening.attrs {
        match attr {
            JSXAttrOrSpread::SpreadElement(spread) => v.expr(&spread.expr),
            JSXAttrOrSpread::JSXAttr(attr) => match &attr.value {
                Some(JSXAttrValue::JSXExprContainer(container)) => jsx_expr(v, &container.expr),
                Some(JSXAttrValue::JSXElement(element)) => v.jsx(element),
                Some(JSXAttrValue::JSXFragment(fragment)) => jsx_children(v, &fragment.children),
                Some(JSXAttrValue::Str(_)) | None => {}
            },
        }
    }
    jsx_children(v, &element.children);
}

fn jsx_children<'a, V: Visit<'a> + ?Sized>(v: &mut V, children: &'a [JSXElementChild]) {
    for child in children {
        match child {
            JSXElementChild::JSXText(_) => {}
            JSXElementChild::JSXExprContainer(container) => jsx_expr(v, &container.expr),
            JSXElementChild::JSXSpreadChild(spread) => v.expr(&spread.expr),
            JSXElementChild::JSXElement(element) => v.jsx(element),
            JSXElementChild::JSXFragment(fragment) => jsx_children(v, &fragment.children),
        }
    }
}

fn jsx_expr<'a, V: Visit<'a> + ?Sized>(v: &mut V, expr: &'a JSXExpr) {
    if let JSXExpr::Expr(expr) = expr {
        v.expr(expr);
    }
}

fn member<'a, V: Visit<'a> + ?Sized>(v: &mut V, obj: &'a Expr, prop: &'a MemberProp) {
    v.expr(obj);
    if let MemberProp::Computed(computed) = prop {
        v.expr(&computed.expr);
    }
}

fn object_prop<'a, V: Visit<'a> + ?Sized>(v: &mut V, prop: &'a PropOrSpread) {
    match prop {
        PropOrSpread::Spread(s) => v.expr(&s.expr),
        PropOrSpread::Prop(p) => {
            if let Some(PropName::Computed(computed)) = prop_key(p) {
                v.expr(&computed.expr);
            }
            match p.as_ref() {
                Prop::KeyValue(kv) => v.expr(&kv.value),
                Prop::Assign(assign) => v.expr(&assign.value),
                Prop::Method(m) => v.function(&m.function),
                Prop::Getter(g) => v.function(&g.function),
                Prop::Setter(s) => v.function(&s.function),
                Prop::Shorthand(_) => {}
            }
        }
    }
}

fn prop_key(prop: &Prop) -> Option<&PropName> {
    match prop {
        Prop::KeyValue(kv) => Some(&kv.key),
        Prop::Method(m) => Some(&m.key),
        Prop::Getter(g) => Some(&g.key),
        Prop::Setter(s) => Some(&s.key),
        Prop::Assign(_) | Prop::Shorthand(_) => None,
    }
}

/// The children of a type.
pub fn walk_type<'a, V: Visit<'a> + ?Sized>(v: &mut V, ty: &'a TsType) {
    match ty {
        TsType::TsTypeRef(reference) => {
            type_args(v, reference.type_params.as_deref());
        }
        TsType::TsTypeLit(literal) => members(v, &literal.members),
        TsType::TsArrayType(array) => v.ts_type(&array.elem_type),
        TsType::TsTupleType(tuple) => tuple.elem_types.iter().for_each(|e| v.ts_type(&e.ty)),
        TsType::TsOptionalType(t) => v.ts_type(&t.type_ann),
        TsType::TsRestType(t) => v.ts_type(&t.type_ann),
        TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(u)) => {
            u.types.iter().for_each(|t| v.ts_type(t));
        }
        TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsIntersectionType(i)) => {
            i.types.iter().for_each(|t| v.ts_type(t));
        }
        TsType::TsConditionalType(c) => {
            for part in [&c.check_type, &c.extends_type, &c.true_type, &c.false_type] {
                v.ts_type(part);
            }
        }
        TsType::TsParenthesizedType(t) => v.ts_type(&t.type_ann),
        TsType::TsTypeOperator(t) => v.ts_type(&t.type_ann),
        TsType::TsIndexedAccessType(t) => {
            v.ts_type(&t.obj_type);
            v.ts_type(&t.index_type);
        }
        // The keys a mapped type maps over (`[K in keyof T]`) are a type too.
        TsType::TsMappedType(m) => {
            let keys = m.type_param.constraint.iter().chain(&m.type_param.default);
            keys.chain(&m.name_type).chain(&m.type_ann).for_each(|t| v.ts_type(t));
        }
        TsType::TsFnOrConstructorType(f) => walk_function_type(v, f),
        TsType::TsTypeQuery(query) => {
            if let TsTypeQueryExpr::Import(import) = &query.expr_name {
                v.import_type(import);
            }
            type_args(v, query.type_args.as_deref());
        }
        TsType::TsImportType(import) => v.import_type(import),
        TsType::TsInferType(infer) => infer.type_param.constraint.iter().for_each(|t| v.ts_type(t)),
        TsType::TsTypePredicate(predicate) => predicate.type_ann.iter().for_each(|t| v.ts_type(&t.type_ann)),
        TsType::TsLitType(literal) => {
            if let TsLit::Tpl(template) = &literal.lit {
                template.types.iter().for_each(|t| v.ts_type(t));
            }
        }
        TsType::TsKeywordType(_) | TsType::TsThisType(_) => {}
    }
}

/// The type parameters, the parameters and the result of a function type or a constructor type.
fn walk_function_type<'a, V: Visit<'a> + ?Sized>(v: &mut V, f: &'a TsFnOrConstructorType) {
    let (generic, params, ret) = match f {
        TsFnOrConstructorType::TsFnType(f) => (&f.type_params, &f.params, &f.type_ann),
        TsFnOrConstructorType::TsConstructorType(c) => (&c.type_params, &c.params, &c.type_ann),
    };
    type_params(v, generic.as_deref());
    for param in params {
        fn_param(v, param);
    }
    v.ts_type(&ret.type_ann);
}

/// The constraints and the defaults of a list of type parameters.
pub fn type_params<'a, V: Visit<'a> + ?Sized>(v: &mut V, params: Option<&'a TsTypeParamDecl>) {
    if let Some(params) = params {
        v.type_params(params);
    }
}

/// The constraints and the defaults of a list of type parameters.
pub fn walk_type_params<'a, V: Visit<'a> + ?Sized>(v: &mut V, params: &'a TsTypeParamDecl) {
    params.params.iter().flat_map(|p| p.constraint.iter().chain(&p.default)).for_each(|t| v.ts_type(t));
}

/// A list of type arguments.
pub fn type_args<'a, V: Visit<'a> + ?Sized>(v: &mut V, args: Option<&'a TsTypeParamInstantiation>) {
    args.into_iter().flat_map(|list| &list.params).for_each(|t| v.ts_type(t));
}

fn fn_param<'a, V: Visit<'a> + ?Sized>(v: &mut V, param: &'a TsFnParam) {
    let ann = match param {
        TsFnParam::Ident(b) => b.type_ann.as_ref(),
        TsFnParam::Array(a) => a.type_ann.as_ref(),
        TsFnParam::Rest(r) => r.type_ann.as_ref(),
        TsFnParam::Object(o) => o.type_ann.as_ref(),
    };
    if let Some(ann) = ann {
        v.ts_type(&ann.type_ann);
    }
}

/// The members of a type literal or an interface.
fn members<'a, V: Visit<'a> + ?Sized>(v: &mut V, members: &'a [TsTypeElement]) {
    for member in members {
        v.type_element(member);
    }
}

/// The types in a member of a type literal or an interface.
pub fn walk_type_element<'a, V: Visit<'a> + ?Sized>(v: &mut V, member: &'a TsTypeElement) {
    let generic = match member {
        TsTypeElement::TsMethodSignature(m) => m.type_params.as_deref(),
        TsTypeElement::TsCallSignatureDecl(c) => c.type_params.as_deref(),
        TsTypeElement::TsConstructSignatureDecl(c) => c.type_params.as_deref(),
        _ => None,
    };
    type_params(v, generic);
    let (params, ann) = match member {
        TsTypeElement::TsPropertySignature(p) => (&[][..], p.type_ann.as_ref()),
        TsTypeElement::TsGetterSignature(g) => (&[][..], g.type_ann.as_ref()),
        TsTypeElement::TsSetterSignature(s) => (std::slice::from_ref(&s.param), None),
        TsTypeElement::TsMethodSignature(m) => (m.params.as_slice(), m.type_ann.as_ref()),
        TsTypeElement::TsCallSignatureDecl(c) => (c.params.as_slice(), c.type_ann.as_ref()),
        TsTypeElement::TsConstructSignatureDecl(c) => (c.params.as_slice(), c.type_ann.as_ref()),
        TsTypeElement::TsIndexSignature(i) => (i.params.as_slice(), i.type_ann.as_ref()),
    };
    for param in params {
        fn_param(v, param);
    }
    if let Some(ann) = ann {
        v.ts_type(&ann.type_ann);
    }
}
