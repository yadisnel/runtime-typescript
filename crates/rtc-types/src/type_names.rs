//! The names the types of a module use (007 FR-001): a type name nothing declares (TS2304, or TS2749 for a value), the
//! value of a `typeof` or of a computed key nothing declares (TS2304) or that is only a type (TS2693, TS2690), and the
//! declarations of one `infer` that do not agree (TS2838). The walk keeps its own scopes, so what it finds does not
//! depend on the order types are built in, and it reads the parts of a type that are never worked out.

use std::collections::HashMap;

use rtc_swc::ast::{
    ArrowFunctionBody, Class, ClassMember, Constructor, Decl, DefaultDecl, Expr, ForHead, Function, Ident, MemberProp,
    Module, ModuleDecl, ModuleItem, ParamOrTsParamProp, Pat, PropName, Stmt, TsConditionalType, TsEntityName,
    TsExprWithTypeArgs, TsFnOrConstructorType, TsFnParam, TsInferType, TsKeywordTypeKind, TsLit, TsNamespaceBody,
    TsParamPropParam, TsType, TsTypeElement, TsTypeParamDecl, TsTypeQueryExpr, UsingDecl, VarDecl, VarDeclOrExpr,
};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, Scope, offset, suggestion};
use crate::builtins::lib_types;
use crate::codes;
use crate::intern::{Type, TypeId, well_known};
use crate::walk::{
    Visit, type_params, walk_class, walk_constructor, walk_decl, walk_expr, walk_item, walk_module, walk_stmt,
    walk_type, walk_type_element, walk_type_params,
};

/// What a name of a scope is.
#[derive(Clone, Copy, Debug, Default)]
struct Meaning {
    value: bool,
    ty: bool,
    /// A type parameter of the class or the interface whose computed key is being read, out of the key's reach.
    barred: bool,
}

const VALUE: Meaning = Meaning { value: true, ty: false, barred: false };
const TYPE: Meaning = Meaning { value: false, ty: true, barred: false };
const BOTH: Meaning = Meaning { value: true, ty: true, barred: false };

/// What the walk finds.
enum Found {
    /// A type name nothing declares, with the closest one that something does.
    Type(Ident, Option<String>),
    /// The name of a type of the library that rt does not have.
    Missing(Ident),
    /// A name read as a value that nothing declares.
    Value(Ident),
    /// The key `[Symbol.name]` of a member of a type, with where its `[` is.
    SymbolKey(Box<Expr>, Span),
    /// A name read as a value that is only a type; whether a mapped type was meant.
    TypeAsValue(Ident, bool),
    /// A type parameter of a class or an interface read in the computed key of one of its members.
    Barred(Ident),
    /// An `infer` whose constraint another of its name does not share.
    Infer(Ident),
    /// The first name of a path to a type, that no scope of the walk has.
    Namespace(Ident),
    /// The word `intrinsic` where a type goes.
    Intrinsic(Span, Intrinsic),
}

/// How the type `intrinsic` is written.
#[derive(Clone, Copy)]
enum Intrinsic {
    /// As all an alias names, which only the library may do.
    Alias,
    /// As the constraint of a type parameter of that name.
    Itself,
    /// Where it is the name of a type that nothing declares.
    Unknown,
}

const INTRINSIC: &str = "intrinsic";

/// The walk of a module's types.
struct Names<'c> {
    checker: &'c Checker,
    scopes: Vec<HashMap<String, Meaning>>,
    /// The scope whose values are out of reach: that of the signature whose type parameters are being read.
    unreached: Option<usize>,
    found: Vec<Found>,
}

/// The primitive types that the official compiler may suggest.
const PRIMITIVES: [&str; 6] = ["string", "number", "boolean", "object", "bigint", "symbol"];

/// The names of the language's own types, which read as values are types all the same.
const TYPE_KEYWORDS: [&str; 9] =
    ["any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "unknown"];

impl Checker {
    /// Reports the names the types of the module use and nothing declares.
    pub(crate) fn check_type_names(&mut self, module: &Module) {
        let mut names = Names { checker: self, scopes: Vec::new(), unreached: None, found: Vec::new() };
        walk_module(&mut names, module);
        for found in names.found {
            match found {
                Found::Type(ident, close) => self.report_unknown_type(&ident, close.as_deref()),
                Found::Missing(ident) => self.report_missing(&ident),
                Found::Value(ident) => {
                    self.unbound_name(&ident);
                }
                Found::SymbolKey(key, at) => self.check_symbol_key(&key, at),
                Found::TypeAsValue(ident, mapped) => self.report_type_as_value(&ident, mapped),
                Found::Barred(ident) => {
                    let message =
                        "A computed property name cannot reference a type parameter from its containing type.";
                    self.report_official(2467, ident.span, message.to_owned());
                }
                Found::Intrinsic(at, how) => self.report_intrinsic(at, how),
                Found::Namespace(ident) => self.check_namespace(&ident),
                Found::Infer(ident) => {
                    let message = format!("All declarations of '{}' must have identical constraints.", ident.sym);
                    self.report_official(2838, ident.span, message);
                }
            }
        }
    }

    fn report_intrinsic(&mut self, at: Span, how: Intrinsic) {
        match how {
            Intrinsic::Alias => {
                let message = "The 'intrinsic' keyword can only be used to declare compiler provided intrinsic types.";
                self.report_official(2795, at, message.to_owned());
            }
            Intrinsic::Itself => {
                self.report_official(2313, at, format!("Type parameter '{INTRINSIC}' has a circular constraint."));
            }
            Intrinsic::Unknown => {
                self.report(codes::UNKNOWN_NAME, at, format!("Cannot find name '{INTRINSIC}'."));
            }
        }
    }

    /// A type name neither the program nor the library declares: TS2709 for a namespace, TS2749 for a value, TS2304
    /// otherwise, or TS2552 with the `close` name that may be meant.
    fn report_unknown_type(&mut self, name: &Ident, close: Option<&str>) {
        let shown = &name.sym;
        if self.lookup_namespace(shown).is_some() || self.is_library_intl(name) {
            let message = format!("Cannot use namespace '{shown}' as a type.");
            self.report_official(2709, name.span, message);
        } else if self.lookup(shown).is_some() || crate::builtins::lib_value(shown) {
            let message = format!(
                "'{shown}' refers to a value, but is being used as a type here. Did you mean 'typeof {shown}'?"
            );
            self.report_numbered(codes::UNKNOWN_NAME, 2749, name.span, message);
        } else {
            let hint = close.map(|close| format!(" Did you mean '{close}'?")).unwrap_or_default();
            self.report(codes::UNKNOWN_NAME, name.span, format!("Cannot find name '{shown}'.{hint}"));
        }
    }

    /// Whether `name` is a type and no value: of the program, of the library or of the language.
    pub(crate) fn is_type_only_name(&self, name: &str) -> bool {
        TYPE_KEYWORDS.contains(&name) || self.lookup_type_name(name).is_some() || crate::builtins::lib_type(name)
    }

    /// TS2693 for a type read as a value; TS2690 when it is the only key of a type literal and a union of keys,
    /// where a mapped type was meant.
    pub(crate) fn report_type_as_value(&mut self, name: &Ident, mapped: bool) {
        let shown = &name.sym;
        let key = if &**shown == "K" { "P" } else { "K" };
        let hint = if mapped { format!(" Did you mean to use '{key} in {shown}'?") } else { String::new() };
        let message = format!("'{shown}' only refers to a type, but is being used as a value here.{hint}");
        self.report_numbered(codes::UNKNOWN_NAME, if mapped { 2690 } else { 2693 }, name.span, message);
    }

    /// Whether every member of a union is a string or a number, or a literal of them: the keys of a mapped type.
    fn is_key_union(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Union(_))
            && self.types.members(ty).into_iter().all(|m| {
                m == well_known::STRING
                    || m == well_known::NUMBER
                    || matches!(self.types.get(m), Type::StringLiteral(_) | Type::NumberLiteral(_))
            })
    }
}

impl<'a> Visit<'a> for Names<'_> {
    fn item(&mut self, item: &'a ModuleItem) {
        // A default interface is no declaration of the walk: its type parameters and heritage are read here.
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item
            && let DefaultDecl::TsInterfaceDecl(interface) = &export.decl
        {
            self.generic(interface.type_params.as_deref(), HashMap::new(), |names| {
                names.heritage(&interface.extends);
                walk_item(names, item);
            });
        } else {
            walk_item(self, item);
        }
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        let mut scope = HashMap::new();
        match stmt {
            Stmt::Block(block) => declare_all(&block.stmts, &mut scope),
            Stmt::Switch(switch) => switch.cases.iter().for_each(|case| declare_all(&case.cons, &mut scope)),
            Stmt::For(looping) => match &looping.init {
                Some(VarDeclOrExpr::VarDecl(var)) => declare_var(var, &mut scope),
                Some(VarDeclOrExpr::UsingDecl(using)) => declare_using(using, &mut scope),
                _ => {}
            },
            Stmt::ForOf(looping) => declare_head(&looping.left, &mut scope),
            Stmt::ForIn(looping) => declare_head(&looping.left, &mut scope),
            Stmt::Try(attempt) => return self.attempt(attempt),
            _ => return walk_stmt(self, stmt),
        }
        self.within(scope, |names| walk_stmt(names, stmt));
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::TsTypeAlias(alias) => {
                self.generic(alias.type_params.as_deref(), HashMap::new(), |names| {
                    let Some(at) = intrinsic(&alias.type_ann) else { return walk_decl(names, decl) };
                    names.found.push(Found::Intrinsic(at, Intrinsic::Alias));
                    type_params(names, alias.type_params.as_deref());
                });
            }
            Decl::TsInterface(interface) => {
                self.generic(interface.type_params.as_deref(), HashMap::new(), |names| {
                    names.heritage(&interface.extends);
                    names.keys(interface.body.body.iter().filter_map(element_key), interface.type_params.as_deref());
                    walk_decl(names, decl);
                });
            }
            Decl::TsModule(module) => {
                let mut scope = HashMap::new();
                let mut body = module.body.as_ref();
                while let Some(TsNamespaceBody::TsNamespaceDecl(inner)) = body {
                    body = Some(&inner.body);
                }
                if let Some(TsNamespaceBody::TsModuleBlock(block)) = body {
                    block.body.iter().for_each(|item| declare_item(item, &mut scope));
                }
                self.within(scope, |names| walk_decl(names, decl));
            }
            _ => walk_decl(self, decl),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        let mut scope = HashMap::new();
        match expr {
            Expr::Arrow(arrow) => {
                arrow.params.iter().for_each(|p| declare_pattern(p, &mut scope));
                self.generic(arrow.type_params.as_deref(), scope, |names| {
                    type_params(names, arrow.type_params.as_deref());
                    arrow.params.iter().for_each(|p| names.pat(p));
                    arrow.return_type.iter().for_each(|t| names.ts_type(&t.type_ann));
                    match arrow.body.as_ref() {
                        ArrowFunctionBody::FunctionBody(body) => names.block(&body.stmts, HashMap::new()),
                        ArrowFunctionBody::Expr(expr) => names.expr(expr),
                    }
                });
            }
            Expr::Fn(function) => {
                scope.extend(function.ident.iter().map(|i| (i.sym.to_string(), VALUE)));
                self.within(scope, |names| walk_expr(names, expr));
            }
            Expr::Class(class) => {
                scope.extend(class.ident.iter().map(|i| (i.sym.to_string(), BOTH)));
                self.within(scope, |names| walk_expr(names, expr));
            }
            _ => walk_expr(self, expr),
        }
    }

    /// The parameters of a function are not in the reach of its type parameters.
    fn type_params(&mut self, params: &'a TsTypeParamDecl) {
        let outer = std::mem::replace(&mut self.unreached, self.scopes.len().checked_sub(1));
        for param in params.params.iter().filter(|param| &*param.name.sym == INTRINSIC) {
            if let Some(at) = param.constraint.as_deref().and_then(intrinsic) {
                self.found.push(Found::Intrinsic(at, Intrinsic::Itself));
            }
        }
        walk_type_params(self, params);
        self.unreached = outer;
    }

    fn function(&mut self, function: &'a Function) {
        let mut scope = HashMap::new();
        function.params.iter().for_each(|p| declare_pattern(&p.pat, &mut scope));
        self.generic(function.type_params.as_deref(), scope, |names| {
            type_params(names, function.type_params.as_deref());
            function.this_param.iter().filter_map(|t| t.type_ann.as_ref()).for_each(|t| names.ts_type(&t.type_ann));
            for param in &function.params {
                param.decorators.iter().for_each(|d| names.expr(&d.expr));
                names.pat(&param.pat);
            }
            function.return_type.iter().for_each(|t| names.ts_type(&t.type_ann));
            function.body.iter().for_each(|body| names.block(&body.stmts, HashMap::new()));
        });
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        // What its body declares joins its parameters: a type of the body read in a parameter is not told apart.
        let mut scope = HashMap::new();
        for param in &constructor.params {
            match param {
                ParamOrTsParamProp::Param(param) => declare_pattern(&param.pat, &mut scope),
                ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                    TsParamPropParam::Ident(binding) => {
                        scope.insert(binding.id.sym.to_string(), VALUE);
                    }
                    TsParamPropParam::Assign(assign) => declare_pattern(&assign.left, &mut scope),
                },
            }
        }
        constructor.body.iter().for_each(|body| declare_all(&body.stmts, &mut scope));
        self.within(scope, |names| walk_constructor(names, constructor));
    }

    fn class(&mut self, class: &'a Class) {
        self.generic(class.type_params.as_deref(), HashMap::new(), |names| {
            names.heritage(&class.implements);
            names.keys(class.body.iter().filter_map(member_key), class.type_params.as_deref());
            walk_class(names, class);
        });
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let Some(at) = intrinsic(ty)
            && !self.scopes.iter().any(|scope| scope.get(INTRINSIC).is_some_and(|own| own.ty))
        {
            self.found.push(Found::Intrinsic(at, Intrinsic::Unknown));
        }
        match ty {
            TsType::TsTypeRef(reference) => {
                match &reference.type_name {
                    TsEntityName::Ident(name) => self.type_name(name),
                    path @ TsEntityName::TsQualifiedName(_) => {
                        let root = leftmost(path);
                        if !self.scopes.iter().any(|scope| scope.contains_key(&*root.sym)) {
                            self.found.push(Found::Namespace(root.clone()));
                        }
                    }
                }
                walk_type(self, ty);
            }
            TsType::TsTypeQuery(query) => {
                if let TsTypeQueryExpr::TsEntityName(name) = &query.expr_name {
                    self.value_name(leftmost(name), false);
                }
                walk_type(self, ty);
            }
            TsType::TsFnOrConstructorType(function) => {
                let (type_params, params) = match function {
                    TsFnOrConstructorType::TsFnType(f) => (&f.type_params, &f.params),
                    TsFnOrConstructorType::TsConstructorType(c) => (&c.type_params, &c.params),
                };
                self.generic(type_params.as_deref(), signature_scope(params), |names| walk_type(names, ty));
            }
            TsType::TsConditionalType(conditional) => self.conditional(conditional),
            TsType::TsMappedType(mapped) => {
                mapped.type_param.constraint.iter().for_each(|t| self.ts_type(t));
                let scope = HashMap::from([(mapped.type_param.name.sym.to_string(), TYPE)]);
                self.within(scope, |names| {
                    mapped.name_type.iter().chain(&mapped.type_ann).for_each(|t| names.ts_type(t));
                });
            }
            TsType::TsTypeLit(literal) => {
                if let [only] = literal.members.as_slice() {
                    self.element(only, true);
                } else {
                    walk_type(self, ty);
                }
            }
            _ => walk_type(self, ty),
        }
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        self.element(member, false);
    }
}

/// Where `ty` is the word `intrinsic`, which reads as a keyword and not as a name.
fn intrinsic(ty: &TsType) -> Option<Span> {
    match ty {
        TsType::TsKeywordType(keyword) if keyword.kind == TsKeywordTypeKind::TsIntrinsicKeyword => Some(keyword.span),
        _ => None,
    }
}

impl Names<'_> {
    /// Runs `walk` with the names of `scope` in reach.
    fn within(&mut self, scope: HashMap<String, Meaning>, walk: impl FnOnce(&mut Self)) {
        self.scopes.push(scope);
        walk(self);
        self.scopes.pop();
    }

    /// [`Self::within`] with type parameters too. `walk` reads their constraints and defaults, in the same scope.
    fn generic(
        &mut self,
        params: Option<&TsTypeParamDecl>,
        mut scope: HashMap<String, Meaning>,
        walk: impl FnOnce(&mut Self),
    ) {
        let params = params.map(|p| p.params.as_slice()).unwrap_or_default();
        for param in params {
            scope.entry(param.name.sym.to_string()).or_default().ty = true;
        }
        self.within(scope, walk);
    }

    /// A `try` with its three blocks, the names of its `catch` binding in reach of the second.
    fn attempt(&mut self, attempt: &rtc_swc::ast::TryStmt) {
        self.block(&attempt.block.stmts, HashMap::new());
        if let Some(handler) = &attempt.handler {
            let mut scope = HashMap::new();
            handler.param.iter().for_each(|p| declare_pattern(p, &mut scope));
            self.block(&handler.body.stmts, scope);
        }
        attempt.finalizer.iter().for_each(|f| self.block(&f.stmts, HashMap::new()));
    }

    fn block(&mut self, stmts: &[Stmt], mut scope: HashMap<String, Meaning>) {
        declare_all(stmts, &mut scope);
        self.within(scope, |names| stmts.iter().for_each(|s| names.stmt(s)));
    }

    /// The computed keys of the members of a class or an interface, where its type parameters are out of reach.
    fn keys<'e>(&mut self, keys: impl Iterator<Item = &'e Expr>, params: Option<&TsTypeParamDecl>) {
        let barred = Meaning { barred: true, ..TYPE };
        let scope = params.iter().flat_map(|p| &p.params).map(|p| (p.name.sym.to_string(), barred)).collect();
        self.within(scope, |names| keys.for_each(|key| names.expr(key)));
    }

    /// The types a class implements or an interface extends.
    fn heritage(&mut self, clauses: &[TsExprWithTypeArgs]) {
        for clause in clauses {
            if let Expr::Ident(name) = clause.expr.as_ref() {
                self.type_name(name);
            }
            clause.type_args.iter().flat_map(|a| &a.params).for_each(|t| self.ts_type(t));
        }
    }

    /// A conditional type: its true branch reads what its `extends` side infers.
    fn conditional(&mut self, conditional: &TsConditionalType) {
        self.ts_type(&conditional.check_type);
        self.ts_type(&conditional.extends_type);
        let mut inferred = Inferred(Vec::new());
        inferred.ts_type(&conditional.extends_type);
        let text = |span: Span| {
            let file = self.checker.modules.get(self.checker.file)?;
            file.text.get(offset(span.lo) as usize..offset(span.hi) as usize)
        };
        // One without a constraint takes the others'.
        let constraints: Vec<(&Ident, &str)> = inferred
            .0
            .iter()
            .filter_map(|i| Some((&i.type_param.name, text(i.type_param.constraint.as_ref()?.span())?)))
            .collect();
        for (name, constraint) in &constraints {
            if constraints.iter().any(|(other, its)| other.sym == name.sym && its != constraint) {
                let all = inferred.0.iter().map(|i| &i.type_param.name).filter(|n| n.sym == name.sym);
                self.found.extend(all.map(|n| Found::Infer(n.clone())));
                break;
            }
        }
        let scope = inferred.0.iter().map(|i| (i.type_param.name.sym.to_string(), TYPE)).collect();
        self.within(scope, |names| names.ts_type(&conditional.true_type));
        self.ts_type(&conditional.false_type);
    }

    /// A member of a type literal or an interface; `alone` for the only one of a type literal, where a union of
    /// keys as a computed key means a mapped type.
    fn element(&mut self, member: &TsTypeElement, alone: bool) {
        let (key, mapped) = match member {
            TsTypeElement::TsPropertySignature(p) if p.computed => (Some(&p.key), alone),
            TsTypeElement::TsMethodSignature(m) if m.computed => (Some(&m.key), false),
            TsTypeElement::TsGetterSignature(g) if g.computed => (Some(&g.key), false),
            TsTypeElement::TsSetterSignature(s) if s.computed => (Some(&s.key), false),
            _ => (None, false),
        };
        if let Some(root) = key.and_then(|key| key_root(key)) {
            if &*root.sym == "Symbol"
                && !self.scopes.iter().any(|scope| scope.get("Symbol").is_some_and(|m| m.value))
                && let Some(key) = key
            {
                let at = self.checker.signature_name(key, true).map_or(key.span(), |(_, at)| at);
                self.found.push(Found::SymbolKey(key.clone(), at));
            }
            let is_name = key.is_some_and(|k| matches!(k.as_ref(), Expr::Ident(_)));
            self.value_name(root, mapped && is_name);
        }
        let (type_params, params): (_, &[TsFnParam]) = match member {
            TsTypeElement::TsMethodSignature(m) => (m.type_params.as_deref(), &m.params),
            TsTypeElement::TsCallSignatureDecl(c) => (c.type_params.as_deref(), &c.params),
            TsTypeElement::TsConstructSignatureDecl(c) => (c.type_params.as_deref(), &c.params),
            TsTypeElement::TsSetterSignature(s) => (None, std::slice::from_ref(&s.param)),
            _ => (None, &[]),
        };
        self.generic(type_params, signature_scope(params), |names| walk_type_element(names, member));
    }

    /// A name read as a type.
    fn type_name(&mut self, name: &Ident) {
        let text = &*name.sym;
        let local = self.scopes.iter().rev().filter_map(|scope| scope.get(text)).find(|m| m.ty);
        if local.is_some_and(|m| m.barred) {
            self.found.push(Found::Barred(name.clone()));
        } else if local.is_none() && self.checker.lookup_type_name(text).is_none() {
            if self.checker.is_library_intl(name) {
                self.found.push(Found::Type(name.clone(), None));
            } else if crate::missing_names::is_missing_type(text) {
                self.found.push(Found::Missing(name.clone()));
            } else if !crate::builtins::lib_type(text) {
                self.found.push(Found::Type(name.clone(), self.closest_type(text)));
            }
        }
    }

    /// The type name closest to `text`, from the nearest scope that has one close enough; the library comes last.
    fn closest_type(&self, text: &str) -> Option<String> {
        let local = self.scopes.iter().rev().map(|scope| {
            let types = scope.iter().filter(|(_, meaning)| meaning.ty && !meaning.barred);
            types.map(|(name, _)| name.as_str()).collect()
        });
        let declared = self.checker.visible_scopes().map(Scope::type_names);
        let library = || PRIMITIVES.into_iter().chain(lib_types().iter().copied());
        let in_scope = |mut names: Vec<&str>| {
            // One order for the names of a scope, so that a tie has one answer.
            names.sort_unstable();
            suggestion(text, names).map(str::to_owned)
        };
        local.chain(declared).find_map(in_scope).or_else(|| suggestion(text, library()).map(str::to_owned))
    }

    /// A name read as a value; `mapped` where a union of keys means a mapped type.
    fn value_name(&mut self, name: &Ident, mapped: bool) {
        let text = &*name.sym;
        // `this` is read by the strict rules, and `arguments` by each function.
        if text == "this" || text == "arguments" {
            return;
        }
        let mut reached = self.scopes.iter().enumerate().filter(|(depth, _)| Some(*depth) != self.unreached);
        if reached.any(|(_, scope)| scope.get(text).is_some_and(|m| m.value)) {
            return;
        }
        let local_type = self.scopes.iter().any(|scope| scope.get(text).is_some_and(|m| m.ty || !m.value));
        if self.checker.lookup(text).is_some() || (!local_type && crate::builtins::lib_value(text)) {
            return;
        }
        if local_type || self.checker.is_type_only_name(text) {
            let ty = self.checker.lookup_type_name(text).filter(|_| mapped && !local_type);
            let union = ty.is_some_and(|ty| self.checker.is_key_union(ty));
            self.found.push(Found::TypeAsValue(name.clone(), union));
        } else {
            self.found.push(Found::Value(name.clone()));
        }
    }
}

/// The `infer` types of an `extends` side.
struct Inferred(Vec<TsInferType>);

impl<'a> Visit<'a> for Inferred {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsInferType(infer) = ty {
            self.0.push(infer.clone());
        }
        if let TsType::TsLitType(literal) = ty
            && let TsLit::Tpl(template) = &literal.lit
        {
            template.types.iter().for_each(|t| self.ts_type(t));
        }
        walk_type(self, ty);
    }
}

/// The first name of `a.b.c`.
pub(crate) fn leftmost(name: &TsEntityName) -> &Ident {
    match name {
        TsEntityName::Ident(ident) => ident,
        TsEntityName::TsQualifiedName(qualified) => leftmost(&qualified.left),
    }
}

/// The first name of a computed key that is a name or a chain of reads.
fn key_root(key: &Expr) -> Option<&Ident> {
    match key {
        Expr::Ident(ident) => Some(ident),
        Expr::Member(member) if matches!(member.prop, MemberProp::Ident(_)) => key_root(&member.obj),
        _ => None,
    }
}

/// The computed key of a member of an interface.
fn element_key(member: &TsTypeElement) -> Option<&Expr> {
    match member {
        TsTypeElement::TsPropertySignature(p) => p.computed.then_some(&p.key),
        TsTypeElement::TsMethodSignature(m) => m.computed.then_some(&m.key),
        _ => None,
    }
}

/// The computed key of a member of a class.
fn member_key(member: &ClassMember) -> Option<&Expr> {
    let key = match member {
        ClassMember::Method(method) => &method.key,
        ClassMember::ClassProp(prop) => &prop.key,
        _ => return None,
    };
    match key {
        PropName::Computed(computed) => Some(&computed.expr),
        _ => None,
    }
}

/// The names of the parameters of a signature, which `typeof` reads in it.
fn signature_scope(params: &[TsFnParam]) -> HashMap<String, Meaning> {
    let mut scope = HashMap::new();
    for param in params {
        match param {
            TsFnParam::Ident(binding) => {
                scope.insert(binding.id.sym.to_string(), VALUE);
            }
            TsFnParam::Rest(rest) => declare_pattern(&rest.arg, &mut scope),
            TsFnParam::Array(array) => declare_pattern(&Pat::Array(array.clone()), &mut scope),
            TsFnParam::Object(object) => declare_pattern(&Pat::Object(object.clone()), &mut scope),
        }
    }
    scope
}

fn declare_pattern(pat: &Pat, scope: &mut HashMap<String, Meaning>) {
    let mut names = Vec::new();
    crate::patterns::pattern_names(pat, &mut names);
    for (name, _) in names {
        scope.entry(name).or_default().value = true;
    }
}

/// Declares the names of a `using`.
fn declare_using(using: &UsingDecl, scope: &mut HashMap<String, Meaning>) {
    using.decls.iter().for_each(|d| declare_pattern(&d.name, scope));
}

fn declare_var(var: &VarDecl, scope: &mut HashMap<String, Meaning>) {
    var.decls.iter().for_each(|d| declare_pattern(&d.name, scope));
}

fn declare_head(head: &ForHead, scope: &mut HashMap<String, Meaning>) {
    match head {
        ForHead::VarDecl(var) => declare_var(var, scope),
        ForHead::UsingDecl(using) => declare_using(using, scope),
        ForHead::Pat(_) => {}
    }
}

/// The names the declarations of a list of statements declare.
fn declare_all(stmts: &[Stmt], scope: &mut HashMap<String, Meaning>) {
    for stmt in stmts {
        if let Stmt::Decl(decl) = stmt {
            declare(decl, scope);
        }
        for decl in crate::check_decl::lone_types(stmt) {
            declare(decl, scope);
        }
    }
}

fn declare_item(item: &ModuleItem, scope: &mut HashMap<String, Meaning>) {
    match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => declare(decl, scope),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => declare(&export.decl, scope),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
            DefaultDecl::Class(c) => scope.extend(c.ident.iter().map(|i| (i.sym.to_string(), BOTH))),
            DefaultDecl::Fn(f) => scope.extend(f.ident.iter().map(|i| (i.sym.to_string(), VALUE))),
            DefaultDecl::TsInterfaceDecl(i) => scope.extend([(i.id.sym.to_string(), TYPE)]),
        },
        ModuleItem::ModuleDecl(ModuleDecl::TsImportEquals(import)) => {
            scope.insert(import.id.sym.to_string(), BOTH);
        }
        _ => {}
    }
}

fn declare(decl: &Decl, scope: &mut HashMap<String, Meaning>) {
    let (name, meaning) = match decl {
        Decl::Var(var) => return declare_var(var, scope),
        Decl::Using(using) => return declare_using(using, scope),
        Decl::Fn(f) => (&f.ident.sym, VALUE),
        Decl::Class(c) => (&c.ident.sym, BOTH),
        Decl::TsEnum(e) => (&e.id.sym, BOTH),
        Decl::TsInterface(i) => (&i.id.sym, TYPE),
        Decl::TsTypeAlias(a) => (&a.id.sym, TYPE),
        Decl::TsModule(module) => match &module.id {
            rtc_swc::ast::TsModuleName::Ident(ident) => (&ident.sym, VALUE),
            rtc_swc::ast::TsModuleName::Str(_) => return,
        },
    };
    let entry = scope.entry(name.to_string()).or_default();
    entry.value |= meaning.value;
    entry.ty |= meaning.ty;
}
