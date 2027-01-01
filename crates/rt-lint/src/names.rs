//! The names a module declares and where each one is read or written, in values and in types. The typed IR has the
//! symbol of a value reference; a rule about unused names needs those of the types too, and those of code that never
//! runs, which the checker does not visit.

use std::collections::HashMap;

use rtc_swc::ast::{
    ArrowFunctionBody, AssignOp, AssignTarget, AssignTargetPat, Class, ClassMember, Constructor, Decl, DefaultDecl,
    ExportSpecifier, Expr, ForHead, Function, Ident, ImportSpecifier, JSXElement, JSXElementName, JSXObject,
    MemberProp, Module, ModuleDecl, ModuleExportName, ModuleItem, ObjectPat, ObjectPatProp, ParamOrTsParamProp, Pat,
    Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, TsEntityName, TsInterfaceDecl, TsParamPropParam, TsType,
    TsTypeElement, TsTypeQueryExpr, VarDecl, VarDeclKind, VarDeclOrExpr,
};
use rtc_swc::common::Span;
use rtc_syntax::walk::{self, Visit};

/// What a name is.
#[derive(Clone, Copy, Debug)]
pub enum Kind<'a> {
    /// A variable, with what a `const` holds.
    Variable(Option<&'a Expr>),
    /// The parameter `at` of its function; `whole` when it is not a part of a pattern.
    Parameter {
        /// Its position.
        at: usize,
        /// Whether the name is all of it.
        whole: bool,
    },
    /// The value a `catch` takes.
    Caught,
    /// A function.
    Function,
    /// A class or an enum, which is a value and a type.
    Class,
    /// An interface or an alias.
    Type,
    /// A name of a module; none for the whole module (`import * as name`).
    Import {
        /// The module, as the import writes it.
        module: &'a str,
        /// The name it exports.
        name: Option<&'a str>,
    },
}

/// A name declared in the module.
#[derive(Clone, Debug)]
pub struct Binding<'a> {
    /// The name.
    pub name: &'a str,
    /// Where the declaration writes it.
    pub span: Span,
    /// What it is.
    pub kind: Kind<'a>,
    /// The scope that declares it.
    pub scope: usize,
    /// Whether another module may read it, or something outside the program gives it.
    pub open: bool,
    /// How many times it is read, as a value or as a type.
    pub reads: usize,
}

impl Binding<'_> {
    const fn is_value(&self) -> bool {
        !matches!(self.kind, Kind::Type)
    }

    const fn is_type(&self) -> bool {
        matches!(self.kind, Kind::Type | Kind::Class | Kind::Import { .. })
    }
}

/// A piece of code with its own names.
#[derive(Debug)]
pub struct Scope<'a> {
    /// The scope it is in; none for the module.
    pub parent: Option<usize>,
    /// The function it is in, by number; the module is 0.
    pub function: usize,
    names: HashMap<&'a str, Vec<usize>>,
}

/// How a name is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Value,
    Type,
    /// `export { name }` or `export default name`, which may be both.
    Both,
    Write,
}

#[derive(Clone, Copy, Debug)]
struct Reference<'a> {
    name: &'a str,
    at: u32,
    scope: usize,
    how: Use,
}

/// The names of a module.
#[derive(Debug, Default)]
pub struct Names<'a> {
    /// The names it declares.
    pub bindings: Vec<Binding<'a>>,
    /// The scopes that declare them; the first one is the module.
    pub scopes: Vec<Scope<'a>>,
    /// The binding of each reference, by where the reference starts.
    pub references: HashMap<u32, usize>,
    /// The scope of each reference that names nothing of the module, by where the reference starts.
    pub unresolved: HashMap<u32, usize>,
    /// Where each name is written after its declaration, and its binding.
    pub writes: Vec<(u32, usize)>,
}

impl<'a> Names<'a> {
    /// Gathers the names of a module.
    #[must_use]
    pub fn of(module: &'a Module) -> Self {
        let mut walker = Walker { names: Self::default(), uses: Vec::new(), scope: 0, functions: 0 };
        walker.names.scopes.push(Scope { parent: None, function: 0, names: HashMap::new() });
        module.body.iter().for_each(|item| walker.declare_item(item));
        walk::walk_module(&mut walker, module);
        let Walker { mut names, uses, .. } = walker;
        for reference in uses {
            names.resolve(reference);
        }
        names
    }

    fn resolve(&mut self, reference: Reference<'a>) {
        let value = reference.how != Use::Type;
        let ty = matches!(reference.how, Use::Type | Use::Both);
        let fits = |binding: &Binding<'_>| (value && binding.is_value()) || (ty && binding.is_type());
        let mut scope = Some(reference.scope);
        while let Some(at) = scope {
            let declared = self.scopes[at].names.get(reference.name).into_iter().flatten().copied();
            let found: Vec<usize> = declared.filter(|binding| fits(&self.bindings[*binding])).collect();
            if let Some(first) = found.first() {
                self.references.insert(reference.at, *first);
                if reference.how == Use::Write {
                    self.writes.push((reference.at, *first));
                } else {
                    for binding in found {
                        self.bindings[binding].reads += 1;
                    }
                }
                return;
            }
            scope = self.scopes[at].parent;
        }
        self.unresolved.insert(reference.at, reference.scope);
    }

    /// The names that code of a scope may use, those of the nearest scope first, without those that others hide.
    #[must_use]
    pub fn visible(&self, scope: usize) -> Vec<&Binding<'a>> {
        let mut found: Vec<&Binding<'a>> = Vec::new();
        let mut next = Some(scope);
        while let Some(at) = next {
            let own = self.bindings.iter().filter(|binding| binding.scope == at);
            let new: Vec<_> = own.filter(|binding| found.iter().all(|other| other.name != binding.name)).collect();
            found.extend(new);
            next = self.scopes[at].parent;
        }
        found
    }

    /// The binding a name refers to; none for a global.
    #[must_use]
    pub fn binding(&self, ident: &Ident) -> Option<&Binding<'a>> {
        self.references.get(&ident.span.lo.0).map(|binding| &self.bindings[*binding])
    }

    /// A binding of the same name that `binding` hides, in the same function.
    #[must_use]
    pub fn hidden(&self, binding: &Binding<'a>) -> Option<&Binding<'a>> {
        let own = &self.scopes[binding.scope];
        let mut scope = own.parent;
        while let Some(at) = scope.filter(|at| self.scopes[*at].function == own.function) {
            let declared = self.scopes[at].names.get(binding.name).into_iter().flatten();
            let hidden = declared
                .map(|other| &self.bindings[*other])
                .find(|other| (other.is_value() && binding.is_value()) || (other.is_type() && binding.is_type()));
            if hidden.is_some() {
                return hidden;
            }
            scope = self.scopes[at].parent;
        }
        None
    }
}

/// The text of a string of the program.
#[must_use]
pub fn str_text(str: &rtc_swc::ast::Str) -> &str {
    str.value.as_str().unwrap_or_default()
}

/// The name of an import or an export.
#[must_use]
pub fn export_name(name: &ModuleExportName) -> &str {
    match name {
        ModuleExportName::Ident(ident) => &ident.sym,
        ModuleExportName::Str(str) => str_text(str),
    }
}

/// Where a name is declared.
#[derive(Clone, Copy)]
struct Place<'a> {
    kind: Kind<'a>,
    open: bool,
}

struct Walker<'a> {
    names: Names<'a>,
    uses: Vec<Reference<'a>>,
    scope: usize,
    functions: usize,
}

impl<'a> Walker<'a> {
    fn declare(&mut self, name: &'a str, span: Span, place: Place<'a>) {
        let binding = self.names.bindings.len();
        let Place { kind, open } = place;
        self.names.bindings.push(Binding { name, span, kind, scope: self.scope, open, reads: 0 });
        self.names.scopes[self.scope].names.entry(name).or_default().push(binding);
    }

    fn declare_ident(&mut self, ident: &'a Ident, place: Place<'a>) {
        self.declare(&ident.sym, ident.span, place);
    }

    /// The names of a pattern; `place` is that of the whole.
    fn declare_pat(&mut self, pat: &'a Pat, place: Place<'a>) {
        let inner = Place {
            kind: match place.kind {
                Kind::Variable(_) => Kind::Variable(None),
                Kind::Parameter { at, .. } => Kind::Parameter { at, whole: false },
                other => other,
            },
            ..place
        };
        match pat {
            Pat::Ident(ident) => self.declare_ident(&ident.id, place),
            Pat::Assign(assign) => self.declare_pat(&assign.left, place),
            Pat::Rest(rest) => self.declare_pat(&rest.arg, inner),
            Pat::Array(array) => array.elems.iter().flatten().for_each(|pat| self.declare_pat(pat, inner)),
            Pat::Object(object) => self.declare_object(object, inner),
            Pat::Expr(_) | Pat::Invalid(_) => {}
        }
    }

    fn declare_object(&mut self, object: &'a ObjectPat, place: Place<'a>) {
        // The names beside a rest are there to be left out of it.
        let rest = object.props.iter().any(|prop| matches!(prop, ObjectPatProp::Rest(_)));
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(pair) => {
                    self.declare_pat(&pair.value, Place { open: place.open || rest, ..place });
                }
                ObjectPatProp::Assign(assign) => {
                    self.declare_ident(&assign.key.id, Place { open: place.open || rest, ..place });
                }
                ObjectPatProp::Rest(rest) => self.declare_pat(&rest.arg, place),
            }
        }
    }

    fn declare_var(&mut self, var: &'a VarDecl, open: bool) {
        for declarator in &var.decls {
            let held = declarator.init.as_deref().filter(|_| var.kind == VarDeclKind::Const);
            self.declare_pat(&declarator.name, Place { kind: Kind::Variable(held), open: open || var.declare });
        }
    }

    fn declare_decl(&mut self, decl: &'a Decl, open: bool) {
        match decl {
            Decl::Var(var) => self.declare_var(var, open),
            Decl::Fn(f) => self.declare_ident(&f.ident, Place { kind: Kind::Function, open: open || f.declare }),
            Decl::Class(c) => self.declare_ident(&c.ident, Place { kind: Kind::Class, open: open || c.declare }),
            Decl::TsEnum(e) => self.declare_ident(&e.id, Place { kind: Kind::Class, open: open || e.declare }),
            Decl::TsInterface(i) => self.declare_ident(&i.id, Place { kind: Kind::Type, open: open || i.declare }),
            Decl::TsTypeAlias(a) => self.declare_ident(&a.id, Place { kind: Kind::Type, open: open || a.declare }),
            // What `using` names is closed at the end of the block, which is its use.
            Decl::Using(using) => {
                let place = Place { kind: Kind::Variable(None), open: true };
                using.decls.iter().for_each(|declarator| self.declare_pat(&declarator.name, place));
            }
            Decl::TsModule(_) => {}
        }
    }

    fn declare_item(&mut self, item: &'a ModuleItem) {
        match item {
            ModuleItem::Stmt(stmt) => self.declare_stmt(stmt),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.declare_decl(&export.decl, true),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                let (ident, kind) = match &export.decl {
                    DefaultDecl::Class(class) => (class.ident.as_ref(), Kind::Class),
                    DefaultDecl::Fn(function) => (function.ident.as_ref(), Kind::Function),
                    DefaultDecl::TsInterfaceDecl(interface) => (Some(&interface.id), Kind::Type),
                };
                if let Some(ident) = ident {
                    self.declare_ident(ident, Place { kind, open: true });
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => {
                let module = str_text(&import.src);
                for specifier in &import.specifiers {
                    let (local, name) = match specifier {
                        ImportSpecifier::Named(named) => {
                            let name = named.imported.as_ref().map_or(&*named.local.sym, export_name);
                            (&named.local, Some(name))
                        }
                        ImportSpecifier::Default(default) => (&default.local, Some("default")),
                        ImportSpecifier::Namespace(whole) => (&whole.local, None),
                    };
                    self.declare_ident(local, Place { kind: Kind::Import { module, name }, open: false });
                }
            }
            ModuleItem::ModuleDecl(_) => {}
        }
    }

    fn declare_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Decl(decl) = stmt {
            self.declare_decl(decl, false);
        }
    }

    /// Runs `body` in a new scope, of a new function or of the same one.
    fn within(&mut self, function: bool, body: impl FnOnce(&mut Self)) {
        let outer = self.scope;
        let number = if function {
            self.functions += 1;
            self.functions
        } else {
            self.names.scopes[outer].function
        };
        self.scope = self.names.scopes.len();
        self.names.scopes.push(Scope { parent: Some(outer), function: number, names: HashMap::new() });
        body(self);
        self.scope = outer;
    }

    fn block(&mut self, stmts: &'a [Stmt]) {
        self.within(false, |w| w.body(stmts));
    }

    fn body(&mut self, stmts: &'a [Stmt]) {
        for stmt in stmts {
            self.declare_stmt(stmt);
        }
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    fn refer(&mut self, ident: &'a Ident, how: Use) {
        self.uses.push(Reference { name: &ident.sym, at: ident.span.lo.0, scope: self.scope, how });
    }

    fn refer_entity(&mut self, entity: &'a TsEntityName, how: Use) {
        match entity {
            TsEntityName::Ident(ident) => self.refer(ident, how),
            TsEntityName::TsQualifiedName(name) => self.refer_entity(&name.left, Use::Both),
        }
    }

    /// The type a class or an interface extends.
    fn refer_parent(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(ident) => self.refer(ident, Use::Type),
            Expr::Member(member) => self.expr(&member.obj),
            _ => {}
        }
    }

    fn interface(&mut self, interface: &'a TsInterfaceDecl) {
        interface.extends.iter().for_each(|parent| self.refer_parent(&parent.expr));
    }

    /// The names an assignment gives a value to; `read` when it also reads the one it changes.
    fn target(&mut self, target: &'a AssignTarget, read: bool) {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Ident(ident)) => {
                if read {
                    self.refer(&ident.id, Use::Value);
                }
                self.refer(&ident.id, Use::Write);
            }
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.assigned_props(object),
            _ => {}
        }
    }

    /// An expression whose value nobody takes: a change of a name in it does not read the name.
    fn dropped(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Update(update) => match update.arg.as_ref() {
                Expr::Ident(ident) => self.refer(ident, Use::Write),
                other => self.expr(other),
            },
            Expr::Assign(assign) => {
                self.target(&assign.left, false);
                walk::walk_expr(self, expr);
            }
            Expr::Paren(paren) => self.dropped(&paren.expr),
            other => self.expr(other),
        }
    }

    /// The parameters of a function; `open` for one without a body.
    fn params(&mut self, params: impl Iterator<Item = &'a Pat>, open: bool) {
        for (at, pat) in params.enumerate() {
            self.declare_pat(pat, Place { kind: Kind::Parameter { at, whole: true }, open });
        }
    }

    fn key(&mut self, key: &'a PropName) {
        if let PropName::Computed(computed) = key {
            self.expr(&computed.expr);
        }
    }

    fn element_name(&mut self, name: &'a JSXElementName) {
        match name {
            // A name in lower case is an element of HTML.
            JSXElementName::Ident(ident) if ident.sym.starts_with(|c: char| !c.is_ascii_lowercase()) => {
                self.refer(ident, Use::Value);
            }
            JSXElementName::JSXMemberExpr(member) => {
                let mut object = &member.obj;
                while let JSXObject::JSXMemberExpr(inner) = object {
                    object = &inner.obj;
                }
                if let JSXObject::Ident(ident) = object {
                    self.refer(ident, Use::Value);
                }
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Walker<'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) if export.src.is_none() => {
                for specifier in &export.specifiers {
                    if let ExportSpecifier::Named(named) = specifier
                        && let ModuleExportName::Ident(ident) = &named.orig
                    {
                        self.refer(ident, Use::Both);
                    }
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => match export.expr.as_ref() {
                // It may be a type.
                Expr::Ident(ident) => self.refer(ident, Use::Both),
                _ => walk::walk_item(self, item),
            },
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => {
                if let DefaultDecl::TsInterfaceDecl(interface) = &export.decl {
                    self.interface(interface);
                }
                walk::walk_item(self, item);
            }
            _ => walk::walk_item(self, item),
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Expr(expr) => self.dropped(&expr.expr),
            Stmt::Block(block) => self.block(&block.stmts),
            Stmt::For(looping) => self.within(false, |w| {
                match &looping.init {
                    Some(VarDeclOrExpr::VarDecl(var)) => w.declare_var(var, false),
                    Some(VarDeclOrExpr::UsingDecl(using)) => w.declare_using(using),
                    _ => {}
                }
                if let Some(update) = &looping.update {
                    w.dropped(update);
                }
                walk_for(w, looping);
            }),
            Stmt::ForOf(looping) => self.within(false, |w| {
                w.head(&looping.left);
                walk::walk_stmt(w, stmt);
            }),
            Stmt::ForIn(looping) => self.within(false, |w| {
                w.head(&looping.left);
                walk::walk_stmt(w, stmt);
            }),
            Stmt::Switch(switch) => {
                self.expr(&switch.discriminant);
                self.within(false, |w| {
                    switch.cases.iter().flat_map(|case| &case.cons).for_each(|stmt| w.declare_stmt(stmt));
                    for case in &switch.cases {
                        case.test.iter().for_each(|test| w.expr(test));
                        case.cons.iter().for_each(|stmt| w.stmt(stmt));
                    }
                });
            }
            Stmt::Try(attempt) => {
                self.block(&attempt.block.stmts);
                if let Some(handler) = &attempt.handler {
                    self.within(false, |w| {
                        let place = Place { kind: Kind::Caught, open: false };
                        handler.param.iter().for_each(|pat| w.declare_pat(pat, place));
                        handler.param.iter().for_each(|pat| w.pat(pat));
                        w.body(&handler.body.stmts);
                    });
                }
                attempt.finalizer.iter().for_each(|block| self.block(&block.stmts));
            }
            _ => walk::walk_stmt(self, stmt),
        }
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::TsInterface(interface) = decl {
            self.interface(interface);
        }
        walk::walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(ident) => return self.refer(ident, Use::Value),
            Expr::Update(update) => {
                if let Expr::Ident(ident) = update.arg.as_ref() {
                    self.refer(ident, Use::Write);
                }
            }
            Expr::Assign(assign) => self.target(&assign.left, assign.op != AssignOp::Assign),
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(ident) = prop.as_ref()
                    {
                        self.refer(ident, Use::Value);
                    }
                }
            }
            Expr::Arrow(arrow) => {
                return self.within(true, |w| {
                    w.params(arrow.params.iter(), false);
                    if let ArrowFunctionBody::FunctionBody(body) = arrow.body.as_ref() {
                        body.stmts.iter().for_each(|stmt| w.declare_stmt(stmt));
                    }
                    walk::walk_expr(w, expr);
                });
            }
            Expr::Fn(function) => {
                return self.within(false, |w| {
                    let place = Place { kind: Kind::Function, open: true };
                    function.ident.iter().for_each(|ident| w.declare_ident(ident, place));
                    walk::walk_expr(w, expr);
                });
            }
            Expr::Class(class) => {
                return self.within(false, |w| {
                    let place = Place { kind: Kind::Class, open: true };
                    class.ident.iter().for_each(|ident| w.declare_ident(ident, place));
                    walk::walk_expr(w, expr);
                });
            }
            _ => {}
        }
        walk::walk_expr(self, expr);
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Ident(ident) => self.assigned(&ident.id),
            Pat::Object(object) => self.assigned_props(object),
            _ => {}
        }
        walk::walk_pat(self, pat);
    }

    fn function(&mut self, function: &'a Function) {
        self.within(true, |w| {
            w.params(function.params.iter().map(|param| &param.pat), function.body.is_none());
            if let Some(body) = &function.body {
                body.stmts.iter().for_each(|stmt| w.declare_stmt(stmt));
            }
            walk::walk_function(w, function);
        });
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        self.within(true, |w| {
            for (at, param) in constructor.params.iter().enumerate() {
                let kind = Kind::Parameter { at, whole: true };
                // A parameter property is a field of the class.
                let open = constructor.body.is_none() || matches!(param, ParamOrTsParamProp::TsParamProp(_));
                match param {
                    ParamOrTsParamProp::Param(param) => w.declare_pat(&param.pat, Place { kind, open }),
                    ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                        TsParamPropParam::Ident(ident) => w.declare_ident(&ident.id, Place { kind, open }),
                        TsParamPropParam::Assign(assign) => w.declare_pat(&assign.left, Place { kind, open }),
                    },
                }
            }
            constructor.body.iter().flat_map(|body| &body.stmts).for_each(|stmt| w.declare_stmt(stmt));
            walk::walk_constructor(w, constructor);
        });
    }

    fn class(&mut self, class: &'a Class) {
        class.implements.iter().for_each(|parent| self.refer_parent(&parent.expr));
        for member in &class.body {
            match member {
                ClassMember::Method(method) => self.key(&method.key),
                ClassMember::ClassProp(prop) => self.key(&prop.key),
                _ => {}
            }
        }
        walk::walk_class(self, class);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        self.element_name(&element.opening.name);
        walk::walk_jsx(self, element);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        match ty {
            TsType::TsTypeRef(reference) => self.refer_entity(&reference.type_name, Use::Type),
            TsType::TsTypeQuery(query) => {
                if let TsTypeQueryExpr::TsEntityName(name) = &query.expr_name {
                    self.refer_entity(name, Use::Value);
                }
            }
            _ => {}
        }
        walk::walk_type(self, ty);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        match member {
            TsTypeElement::TsPropertySignature(prop) if prop.computed => self.expr(&prop.key),
            TsTypeElement::TsMethodSignature(method) if method.computed => self.expr(&method.key),
            _ => {}
        }
        walk::walk_type_element(self, member);
    }
}

impl<'a> Walker<'a> {
    /// A name in a pattern: a declaration of this scope, or a name an assignment writes.
    fn assigned(&mut self, ident: &'a Ident) {
        let declared = self.names.scopes[self.scope].names.get(&*ident.sym).into_iter().flatten();
        if !declared.into_iter().any(|binding| self.names.bindings[*binding].span == ident.span) {
            self.refer(ident, Use::Write);
        }
    }

    fn assigned_props(&mut self, object: &'a ObjectPat) {
        for prop in &object.props {
            if let ObjectPatProp::Assign(assign) = prop {
                self.assigned(&assign.key.id);
            }
        }
    }

    fn head(&mut self, head: &'a ForHead) {
        match head {
            ForHead::VarDecl(var) => self.declare_var(var, false),
            ForHead::UsingDecl(using) => self.declare_using(using),
            ForHead::Pat(_) => {}
        }
    }

    /// The names of the `using` of a loop, which the end of the loop uses.
    fn declare_using(&mut self, using: &'a rtc_swc::ast::UsingDecl) {
        let place = Place { kind: Kind::Variable(None), open: true };
        using.decls.iter().for_each(|declarator| self.declare_pat(&declarator.name, place));
    }
}

/// The parts of a `for` but its update.
fn walk_for<'a>(walker: &mut Walker<'a>, looping: &'a rtc_swc::ast::ForStmt) {
    let declared = match &looping.init {
        Some(VarDeclOrExpr::VarDecl(var)) => var.decls.as_slice(),
        Some(VarDeclOrExpr::UsingDecl(using)) => using.decls.as_slice(),
        Some(VarDeclOrExpr::Expr(init)) => {
            walker.dropped(init);
            &[]
        }
        None => &[],
    };
    for declarator in declared {
        walker.pat(&declarator.name);
        declarator.init.iter().for_each(|init| walker.expr(init));
    }
    looping.test.iter().for_each(|test| walker.expr(test));
    walker.stmt(&looping.body);
}

/// The property a member expression reads, when its name is written.
#[must_use]
pub fn member_name(prop: &MemberProp) -> Option<&str> {
    match prop {
        MemberProp::Ident(name) => Some(&name.sym),
        MemberProp::Computed(computed) => match computed.expr.as_ref() {
            Expr::Lit(rtc_swc::ast::Lit::Str(str)) => Some(str_text(str)),
            _ => None,
        },
        MemberProp::PrivateName(_) => None,
    }
}
