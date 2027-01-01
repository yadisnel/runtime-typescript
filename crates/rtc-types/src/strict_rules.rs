//! The strict-mode rules over the typed IR: each construct of the "Rejected" table, and
//! each construct of the "Accepted with limits" table past its limit, is a diagnostic with its `strict::` code, at
//! the span and with the message and label the strict suite expects. A part of a program with a type error gets no
//! strict-mode diagnostic.

use rtc_swc::ast::{
    AssignTarget, BinaryOp, Callee, Class, Decl, Expr, Function, Lit, MemberProp, Module, ModuleDecl, ModuleItem, Pat,
    Prop, PropOrSpread, SimpleAssignTarget, Stmt, TsEntityName, TsKeywordTypeKind, TsModuleName, TsType, UnaryOp,
    VarDeclKind,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::Diagnostic;
use crate::arities::Functions;
use crate::binder::offset;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::{ClassIr, ModuleIr, Program};
use crate::kept_library::Ruled;
use crate::strict_this::{ThisContext, accessor};
use crate::walk::{Visit, walk_class, walk_expr, walk_function, walk_module, walk_stmt, walk_type};

/// The strict-mode diagnostics of a checked program: `texts` are the sources of its files, by index. A diagnostic
/// inside a top-level item that has a type error among `type_errors` is dropped. The modules of a library that broke no
/// rule in another program like this one are not walked again.
pub(crate) fn check(
    program: &Program,
    texts: &[&str],
    type_errors: &[Diagnostic],
    library: Option<&Ruled>,
) -> Vec<Diagnostic> {
    // A declaration file declares the library's types; the rules are for the program's code.
    let modules = program.modules.iter().filter(|m| !m.name.ends_with(".d.ts"));
    let (mut modules, own): (Vec<&ModuleIr>, Vec<&ModuleIr>) =
        modules.partition(|module| library.is_some_and(|library| library.has(module.file)));
    if library.is_some_and(|library| library.is_right_in(program)) {
        modules.clear();
    }
    let of_library = modules.len();
    modules.extend(own);
    let dotted: Vec<Option<Module>> = modules.iter().map(|m| crate::literal_members::dotted(&m.ast)).collect();
    let (mut out, mut scratch, functions) = (Vec::new(), None, std::cell::OnceCell::new());
    for (at, (module, dotted)) in modules.into_iter().zip(&dotted).enumerate() {
        // The functions of the program are those of its own modules too.
        if at == of_library
            && let Some(library) = library.filter(|_| at > 0 && out.is_empty() && functions.get().is_none())
            && !type_errors.iter().any(|error| library.has(error.file))
        {
            library.set_right_in(program);
        }
        let ast = dotted.as_ref().unwrap_or(&module.ast);
        let mut rules = Rules::new((program, &functions), module.file, &module.name, texts[module.file]);
        rules.scratch = scratch;
        rules.module_level(ast);
        walk_module(&mut rules, ast);
        scratch = rules.scratch.take();
        let items: Vec<(u32, u32)> =
            module.ast.body.iter().map(|item| (offset(item.span().lo), offset(item.span().hi))).collect();
        let broken = |d: &Diagnostic| {
            items.iter().any(|&(start, end)| {
                d.start >= start
                    && d.end <= end
                    && type_errors.iter().any(|e| e.file == d.file && e.start >= start && e.end <= end)
            })
        };
        // What the official compiler reports too is an error beside any other.
        out.extend(rules.out.into_iter().filter(|d| d.official != 0 || !broken(d)));
    }
    out.sort_by_key(|d| (d.file, d.start, d.end));
    out
}

/// The walk of one module.
pub(crate) struct Rules<'a> {
    pub program: &'a Program,
    pub file: usize,
    /// The module's path under `src`.
    pub name: &'a str,
    pub text: &'a str,
    pub out: Vec<Diagnostic>,
    /// The types of the program and those that a relation adds when it expands an instance of a generic type. The copy
    /// is made once, for the first relation of the program.
    pub scratch: Option<Interner>,
    pub this: Vec<ThisContext>,
    /// The labels around the walk, innermost last, each with whether it labels a loop.
    labels: Vec<(String, bool)>,
    /// How many functions enclose the walk.
    pub functions: usize,
    /// The names of the functions around the walk, innermost last.
    pub function_names: Vec<String>,
    /// For each class or object literal around the walk, how many functions enclosed it: a function met at that
    /// depth is one of its methods, where `this` has a known type.
    class_members: Vec<usize>,
    /// For each entry of `class_members`, whether it is an object literal: only its accessors have the literal as
    /// `this`. A function written as a class field's value has a `this` of its own.
    object_members: Vec<bool>,
    /// The getters and setters of the object literals around the walk.
    accessors: Vec<Span>,
    /// For each function around the walk, whether it is a standard decorator.
    decorators: Vec<bool>,
    /// How many `satisfies` types enclose the walk: a type there checks a shape and gives no value a type.
    satisfies: usize,
    /// The `Symbol()` calls that initialize a `const` declared `unique symbol`, which the rules accept.
    pub unique_symbols: Vec<Span>,
    /// The `new Array(n)` that a `.fill(value)` leaves without holes.
    pub filled_arrays: Vec<Span>,
    /// The names of modules that only say where a member is, as `shapes` in `shapes.area`.
    pub module_names: Vec<Span>,
    /// The reads of `globalThis`, of a method, of a `prototype` or of a `constructor` that rt has where they are.
    pub settled: Vec<Span>,
    /// The functions that an expression calls, tags with, decorates with or takes a member of.
    pub used_functions: Vec<Span>,
    /// The functions of the program, for the `length` and the `name` of one.
    pub functions_told: &'a std::cell::OnceCell<Functions<'a>>,
    /// What `strict::inherited-member` knows of the module.
    pub inherited: crate::inherited_members::Known,
}

impl<'a> Rules<'a> {
    fn new(
        (program, functions_told): (&'a Program, &'a std::cell::OnceCell<Functions<'a>>),
        file: usize,
        name: &'a str,
        text: &'a str,
    ) -> Self {
        Self {
            program,
            file,
            name,
            text,
            out: Vec::new(),
            scratch: None,
            this: vec![ThisContext::Module],
            labels: Vec::new(),
            functions: 0,
            function_names: Vec::new(),
            class_members: Vec::new(),
            object_members: Vec::new(),
            accessors: Vec::new(),
            unique_symbols: Vec::new(),
            filled_arrays: Vec::new(),
            module_names: Vec::new(),
            settled: Vec::new(),
            used_functions: Vec::new(),
            functions_told,
            inherited: crate::inherited_members::Known::default(),
            satisfies: 0,
            decorators: Vec::new(),
        }
    }

    /// Records a diagnostic from byte `start` to byte `end` of the module's text.
    pub fn emit(&mut self, code: &'static str, start: u32, end: u32, message: String, label: String) {
        self.out.push(Diagnostic { code, file: self.file, start, end, message, label, official: 0 });
    }

    /// Records a diagnostic at a span.
    pub fn emit_at(&mut self, code: &'static str, span: Span, message: String, label: String) {
        self.emit(code, offset(span.lo), offset(span.hi), message, label);
    }

    /// Whether a rule already reported a construct that holds `span`.
    pub fn is_reported(&self, span: Span) -> bool {
        let (start, end) = (offset(span.lo), offset(span.hi));
        self.out.iter().any(|d| d.file == self.file && d.start <= start && end <= d.end)
    }

    /// The source text of a span.
    pub fn source(&self, span: Span) -> &'a str {
        let (start, end) = (offset(span.lo) as usize, offset(span.hi) as usize);
        self.text.get(start..end).unwrap_or_default()
    }

    /// The offset just after the first `)` at or after `from`, skipping spaces.
    fn after_paren(&self, from: BytePos) -> u32 {
        let start = offset(from) as usize;
        let rest = self.text.get(start..).unwrap_or_default();
        let at = rest.find(')').map_or(0, |i| i + 1);
        u32::try_from(start + at).unwrap_or(u32::MAX)
    }

    /// The type of an expression of this module.
    pub fn type_of(&self, expr: &Expr) -> Option<TypeId> {
        self.program.type_of(self.file, expr)
    }

    /// The name of a type: its declared name, or how it is displayed.
    pub fn type_name(&self, ty: TypeId) -> String {
        self.program.types.name(ty).map_or_else(|| self.program.types.display(ty), str::to_owned)
    }

    /// Whether `ident` names a binding of the program rather than a global.
    pub fn is_bound(&self, ident: &rtc_swc::ast::Ident) -> bool {
        self.program.symbol_of(self.file, ident).is_some()
    }

    /// Whether `expr` is the global named `name`, read directly.
    pub fn is_global(&self, expr: &Expr, name: &str) -> bool {
        matches!(strip(expr), Expr::Ident(ident) if &*ident.sym == name && !self.is_bound(ident))
    }

    /// Module-level data that a getter or a setter of a module-level object writes (`strict::shared-mutation`).
    fn module_level(&mut self, module: &'a Module) {
        for item in &module.body {
            let decl = match item {
                ModuleItem::Stmt(Stmt::Decl(Decl::Var(var))) => var,
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
                    Decl::Var(var) => var,
                    _ => continue,
                },
                _ => continue,
            };
            for declarator in &decl.decls {
                let (Pat::Ident(binding), Some(init)) = (&declarator.name, declarator.init.as_deref()) else {
                    continue;
                };
                let Some(object) = self.shared_object(init) else { continue };
                self.accessor_writes(&binding.id.sym, object);
            }
        }
    }

    /// The object literal a module-level binding holds, directly or through `Object.freeze`.
    fn shared_object(&self, init: &'a Expr) -> Option<&'a rtc_swc::ast::ObjectLit> {
        match strip(init) {
            Expr::Object(object) => Some(object),
            Expr::Call(call) if crate::strict_calls::is_freeze(self, call) => {
                match call.args.first().map(|a| strip(&a.expr)) {
                    Some(Expr::Object(object)) => Some(object),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The writes to module-level data in the getters and setters of the shared object `object_name`.
    fn accessor_writes(&mut self, object_name: &str, object: &'a rtc_swc::ast::ObjectLit) {
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let function = match prop.as_ref() {
                Prop::Getter(getter) => &getter.function,
                Prop::Setter(setter) => &setter.function,
                _ => continue,
            };
            let mut writes = crate::strict_calls::ModuleWrites { rules: self, found: Vec::new() };
            walk_function(&mut writes, function);
            let found = writes.found;
            for (span, written) in found {
                let message = format!("a getter of the shared object '{object_name}' writes module-level data");
                let label = format!("writes '{written}', of which each core has its own copy");
                self.emit_at("strict::shared-mutation", span, message, label);
            }
        }
    }

    fn stmt_rules(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ForIn(looping) => {
                self.head_var(&looping.left);
                let end = self.after_paren(looping.right.span().hi);
                let message = "'for…in' walks the keys of an object at run time".to_owned();
                self.emit("strict::for-in", offset(looping.span.lo), end, message, "'for…in' loop".to_owned());
            }
            Stmt::ForOf(looping) => self.head_var(&looping.left),
            Stmt::For(looping) => {
                if let Some(rtc_swc::ast::VarDeclOrExpr::VarDecl(var)) = &looping.init
                    && var.kind == VarDeclKind::Var
                {
                    self.var_rule(var.span);
                }
            }
            Stmt::With(with) => {
                crate::global_values::settle(self, &with.obj);
                let end = self.after_paren(with.obj.span().hi);
                let message = "'with' hides which object a name comes from".to_owned();
                self.emit("strict::with", offset(with.span.lo), end, message, "'with' statement".to_owned());
            }
            Stmt::Continue(cont) => self.label_rule(cont),
            Stmt::Throw(throw) => self.throw_rule(throw),
            Stmt::Return(ret) => self.return_rule(ret),
            Stmt::Decl(Decl::TsModule(module)) if !module.declare => self.namespace_rule(module),
            _ => {}
        }
    }

    /// A `var` in the head of a `for…in` or `for…of`.
    fn head_var(&mut self, head: &rtc_swc::ast::ForHead) {
        if let rtc_swc::ast::ForHead::VarDecl(var) = head
            && var.kind == VarDeclKind::Var
        {
            self.var_rule(var.span);
        }
    }

    /// `continue` to a label that is not on a loop (`strict::label`).
    fn label_rule(&mut self, cont: &rtc_swc::ast::ContinueStmt) {
        if let Some(label) = &cont.label
            && let Some((_, false)) = self.labels.iter().rev().find(|(name, _)| *name == *label.sym)
        {
            let message = "'continue' names a label that is not on a loop".to_owned();
            let what = format!("'{}' labels a block", label.sym);
            self.emit_at("strict::label", cont.span, message, what);
        }
    }

    /// `return class …` in a function (`strict::class-factory`).
    fn return_rule(&mut self, ret: &rtc_swc::ast::ReturnStmt) {
        if let Some(Expr::Class(class)) = ret.arg.as_deref().map(strip)
            && self.functions > 0
            && self.decorators.last() == Some(&true)
        {
            self.decorator_shape(ret, class);
            return;
        }
        if let Some(Expr::Class(class)) = ret.arg.as_deref().map(strip)
            && self.functions > 0
        {
            let end = offset(class.class.span.lo) + 5;
            let message = "a function that returns a class makes a type at run time".to_owned();
            let label = self
                .function_names
                .last()
                .map_or_else(|| "class returned by a function".to_owned(), |n| format!("class returned by '{n}'"));
            self.emit("strict::class-factory", offset(ret.span.lo), end, message, label);
        }
    }

    /// A class decorator that returns a class with fields of its own: the decorated class changes shape
    /// (`strict::decorator-shape`), at the `return` up to the class's parent.
    fn decorator_shape(&mut self, ret: &rtc_swc::ast::ReturnStmt, class: &rtc_swc::ast::ClassExpr) {
        let added = class.class.body.iter().find_map(|member| match member {
            rtc_swc::ast::ClassMember::ClassProp(prop) if !prop.is_static => crate::classes::prop_name(&prop.key),
            _ => None,
        });
        let Some(added) = added else { return };
        let end = class.class.super_class.as_ref().map_or(offset(class.class.span.lo) + 5, |s| offset(s.span().hi));
        let decorated = self.function_names.last().and_then(|f| self.decorated_by(f)).unwrap_or_default();
        let message = "a class decorator returns a class of another shape".to_owned();
        let label = format!("adds the field '{added}' to '{decorated}'");
        self.emit("strict::decorator-shape", offset(ret.span.lo), end, message, label);
    }

    /// The class of the module that the decorator `function` decorates.
    fn decorated_by(&self, function: &str) -> Option<String> {
        let module = self.program.module(self.file)?;
        module.ast.body.iter().find_map(|item| {
            let class = match item {
                ModuleItem::Stmt(Stmt::Decl(Decl::Class(c))) => c,
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(e)) => match &e.decl {
                    Decl::Class(c) => c,
                    _ => return None,
                },
                _ => return None,
            };
            class
                .class
                .decorators
                .iter()
                .any(|d| matches!(d.expr.as_ref(), Expr::Ident(i) if *i.sym == *function))
                .then(|| class.ident.sym.to_string())
        })
    }

    /// A decorator on a parameter, which only the legacy proposal has (`strict::legacy-decorator`).
    fn parameter_decorators(&mut self, decorators: &[rtc_swc::ast::Decorator]) {
        for decorator in decorators {
            let message = "parameter decorators exist only in the legacy decorator proposal".to_owned();
            self.emit_at("strict::legacy-decorator", decorator.span, message, "parameter decorator".to_owned());
        }
    }

    /// A `namespace` or `module` block (`strict::namespace`); one with a quoted name is a type error (TS1035).
    fn namespace_rule(&mut self, module: &rtc_swc::ast::TsModuleDecl) {
        let TsModuleName::Ident(name) = &module.id else { return };
        let keyword = if module.namespace { "namespace" } else { "module" };
        let message = format!("'{keyword}' blocks are not ES modules");
        self.emit(
            "strict::namespace",
            offset(module.span.lo),
            offset(name.span.hi),
            message,
            format!("{keyword} block"),
        );
    }

    /// The `Symbol()` calls that initialize a `const` annotated `unique symbol`.
    fn unique_symbol_constants(&mut self, var: &rtc_swc::ast::VarDecl) {
        if var.kind != VarDeclKind::Const {
            return;
        }
        for declarator in &var.decls {
            let Pat::Ident(binding) = &declarator.name else { continue };
            let unique = binding.type_ann.as_ref().is_some_and(|ann| {
                matches!(ann.type_ann.as_ref(), TsType::TsTypeOperator(op) if op.op == rtc_swc::ast::TsTypeOperatorOp::Unique)
            });
            if unique && let Some(Expr::Call(call)) = declarator.init.as_deref().map(strip) {
                self.unique_symbols.push(call.span);
            }
        }
    }

    fn var_rule(&mut self, span: Span) {
        let start = offset(span.lo);
        let message = "'var' is scoped to the function, not to the block".to_owned();
        self.emit("strict::var", start, start + 3, message, "'var' declaration".to_owned());
    }

    /// `throw` of a value whose type is neither an error class nor one that may hold an error, like `unknown`
    /// (`strict::throw-non-error`).
    fn throw_rule(&mut self, throw: &rtc_swc::ast::ThrowStmt) {
        let thrown = match strip(&throw.arg) {
            Expr::Object(_) => Some("an object literal"),
            Expr::Array(_) => Some("an array"),
            arg => self.type_of(arg).and_then(|ty| self.non_error(ty)),
        };
        if let Some(thrown) = thrown {
            let message = "'throw' of a value that is not an Error loses its stack and its type".to_owned();
            self.emit_at("strict::throw-non-error", throw.span, message, format!("throws {thrown}"));
        }
    }

    /// What a value of type `ty` is when it is no error; for a union, what the first such member is.
    fn non_error(&self, ty: TypeId) -> Option<&'static str> {
        let types = &self.program.types;
        match types.get(ty) {
            _ if ty == well_known::ERROR => None,
            Type::Union(members) => members.iter().find_map(|member| self.non_error(*member)),
            Type::Param(param) => types.constraint(*param).and_then(|bound| self.non_error(bound)),
            Type::Array { .. } | Type::Tuple { .. } => Some("an array"),
            Type::Class(_) => Some("a class"),
            Type::EnumMember { .. } => Some("a member of an enum"),
            Type::Object { calls, .. } if !calls.is_empty() => Some("a function"),
            Type::Object { .. } | Type::Instance { .. } => {
                (!self.is_error_object(ty)).then_some("an object whose class does not extend Error")
            }
            _ => primitive_name(types, ty),
        }
    }

    /// Whether `ty` is the type of the objects of an error class of the library or of a class that extends one.
    fn is_error_object(&self, ty: TypeId) -> bool {
        let generic = |ty: TypeId| match self.program.types.get(ty) {
            Type::Instance { generic, .. } => Some(*generic),
            _ => None,
        };
        if self.program.library_interface(ty).is_some_and(|(name, _)| name == "DOMException") {
            return true;
        }
        let classes = &self.program.classes;
        let own =
            |class: &ClassIr| class.instance == ty || (generic(ty).is_some() && generic(class.instance) == generic(ty));
        let class = classes.iter().find(|class| own(class));
        std::iter::successors(class, |class| class.base.map(|base| &classes[base]))
            .any(|class| self.program.declares_errors(class.file))
    }

    fn type_rules(&mut self, ty: &'a TsType) {
        match ty {
            TsType::TsKeywordType(keyword) if keyword.kind == TsKeywordTypeKind::TsAnyKeyword => {
                let message = "the type 'any' turns off type checking".to_owned();
                self.emit_at("strict::any", keyword.span, message, "'any' is not allowed".to_owned());
            }
            TsType::TsKeywordType(keyword) if keyword.kind == TsKeywordTypeKind::TsObjectKeyword => {}
            TsType::TsTypeRef(reference) => self.type_ref_rules(reference),
            TsType::TsMappedType(mapped)
                if self.satisfies == 0 && self.program.is_open_record(self.file, mapped.span) =>
            {
                let message = "an index signature gives no fixed shape to the object".to_owned();
                self.emit_at("strict::index-signature", mapped.span, message, "keys that name no field".to_owned());
            }
            TsType::TsTypeLit(literal) => {
                if literal.members.is_empty() {
                    let message = "'{}' accepts every value but null and undefined".to_owned();
                    self.emit_at("strict::opaque-type", literal.span, message, "opaque type '{}'".to_owned());
                }
                let gives_types = self.satisfies == 0;
                for member in literal.members.iter().filter(|_| gives_types) {
                    if let rtc_swc::ast::TsTypeElement::TsIndexSignature(signature) = member {
                        self.index_signature(signature.span);
                    }
                }
            }
            _ => {}
        }
    }

    /// An index signature (`strict::index-signature`).
    fn index_signature(&mut self, at: Span) {
        let message = "an index signature gives no fixed shape to the object".to_owned();
        self.emit_at("strict::index-signature", at, message, "index signature".to_owned());
    }

    /// `Function` and `Object` as types (`strict::opaque-type`), and `Record` with keys that name no field
    /// (`strict::index-signature`).
    fn type_ref_rules(&mut self, reference: &rtc_swc::ast::TsTypeRef) {
        if let TsEntityName::Ident(name) = &reference.type_name
            && reference.type_params.is_none()
            && !self.declares_type(&name.sym)
        {
            let message = match &*name.sym {
                "Function" => Some("'Function' says nothing about the parameters or the result"),
                "Object" => Some("'Object' says nothing about the fields"),
                _ => None,
            };
            if let Some(message) = message {
                let label = format!("opaque type '{}'", name.sym);
                self.emit_at("strict::opaque-type", reference.span, message.to_owned(), label);
            }
        }
        if self.satisfies == 0 && self.program.is_open_record(self.file, reference.span) {
            let message = "an index signature gives no fixed shape to the object".to_owned();
            self.emit_at("strict::index-signature", reference.span, message, "'Record' with a string key".to_owned());
        }
    }
}

impl<'a> Visit<'a> for Rules<'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::TsExportAssignment(export)) => {
                let message = "'export =' is a CommonJS export".to_owned();
                self.emit_at("strict::require", export.span, message, "CommonJS export".to_owned());
            }
            ModuleItem::ModuleDecl(ModuleDecl::TsImportEquals(import))
                if matches!(import.module_ref, rtc_swc::ast::TsModuleRef::TsExternalModuleRef(_)) =>
            {
                let message = "'import … = require()' is a CommonJS import".to_owned();
                self.emit_at("strict::require", import.span, message, "CommonJS import".to_owned());
            }
            _ => {}
        }
        crate::walk::walk_item(self, item);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        self.stmt_rules(stmt);
        if let Stmt::ForOf(looping) = stmt {
            crate::any_use::used(self, &looping.right);
        }
        match stmt {
            Stmt::Labeled(labeled) => {
                let is_loop = matches!(
                    labeled.body.as_ref(),
                    Stmt::For(_) | Stmt::ForIn(_) | Stmt::ForOf(_) | Stmt::While(_) | Stmt::DoWhile(_)
                );
                self.labels.push((labeled.label.sym.to_string(), is_loop));
                walk_stmt(self, stmt);
                self.labels.pop();
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Var(var) => {
                if var.kind == VarDeclKind::Var {
                    self.var_rule(var.span);
                }
                self.unique_symbol_constants(var);
                crate::class_values::declared(self, var);
                crate::inherited_members::note_constants(self, var);
                var.decls.iter().for_each(|declarator| crate::global_values::pattern_rule(self, declarator));
            }
            Decl::Fn(function) => {
                self.function_names.push(function.ident.sym.to_string());
                crate::walk::walk_decl(self, decl);
                self.function_names.pop();
                return;
            }
            Decl::TsInterface(interface) => {
                for member in &interface.body.body {
                    if let rtc_swc::ast::TsTypeElement::TsIndexSignature(signature) = member {
                        self.index_signature(signature.span);
                    }
                }
            }
            _ => {}
        }
        crate::walk::walk_decl(self, decl);
    }

    fn pat(&mut self, pat: &'a Pat) {
        match pat {
            Pat::Object(pattern) => {
                crate::detached::pattern_rule(self, pattern);
                crate::generic_reads::pattern_rule(self, pattern);
                crate::class_values::pattern_rule(self, pattern);
            }
            Pat::Expr(target) => crate::strict_calls::target_rules(self, target, target.span()),
            _ => {}
        }
        crate::walk::walk_pat(self, pat);
    }

    fn function(&mut self, function: &'a Function) {
        // A method of a class, an accessor of an object literal, or a function a standard decorator returns to stand
        // for a member, has a known `this`.
        let is_member = self.class_members.last() == Some(&self.functions);
        let of_literal =
            is_member && self.object_members.last() == Some(&true) && !self.accessors.contains(&function.span);
        let method = is_member && !of_literal || self.decorators.last() == Some(&true);
        self.decorators.push(is_decorator(function));
        for param in &function.params {
            self.parameter_decorators(&param.decorators);
        }
        let typed = function.this_param.as_ref().is_some_and(|this| this.type_ann.is_some())
            || self.program.has_contextual_this(self.file, function.span);
        self.this.push(match (method, typed) {
            (true, _) => ThisContext::Class,
            (false, true) => ThisContext::TypedFunction,
            (false, false) if of_literal => ThisContext::LiteralMethod,
            (false, false) => ThisContext::Function,
        });
        self.functions += 1;
        walk_function(self, function);
        self.functions -= 1;
        self.this.pop();
        self.decorators.pop();
    }

    fn class(&mut self, class: &'a Class) {
        crate::generic_reads::note_decorators(self, class);
        crate::method_writes::field_rule(self, class);
        for member in &class.body {
            if let rtc_swc::ast::ClassMember::TsIndexSignature(signature) = member {
                // The typed arrays of `std/lang/` have elements, which the compiler reads by their index.
                if !crate::lang::is_text_of_core(self.text) {
                    self.index_signature(signature.span);
                }
            }
            if let rtc_swc::ast::ClassMember::Constructor(constructor) = member {
                for param in &constructor.params {
                    match param {
                        rtc_swc::ast::ParamOrTsParamProp::Param(p) => self.parameter_decorators(&p.decorators),
                        rtc_swc::ast::ParamOrTsParamProp::TsParamProp(p) => self.parameter_decorators(&p.decorators),
                    }
                }
            }
        }
        // In the members of a class `this` is the instance: its methods are the functions met at this depth.
        self.this.push(ThisContext::Class);
        self.class_members.push(self.functions);
        self.object_members.push(false);
        walk_class(self, class);
        self.object_members.pop();
        self.class_members.pop();
        self.this.pop();
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        self.type_rules(ty);
        // `typeof this.x` reads `this` as an expression does.
        if let TsType::TsTypeQuery(query) = ty
            && let rtc_swc::ast::TsTypeQueryExpr::TsEntityName(name) = &query.expr_name
            && let Some(this) = leftmost(name).filter(|root| &*root.sym == "this")
            && !self.has_this()
        {
            self.free_this(this.span);
        }
        walk_type(self, ty);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Member(member) = expr
            && matches!(member.obj.as_ref(), Expr::This(_))
            && !self.has_this()
        {
            self.member_of_free_this(member.span);
            if let MemberProp::Computed(computed) = &member.prop {
                self.expr(&computed.expr);
            }
            return;
        }
        if let Expr::This(this) = expr
            && !self.has_this()
        {
            self.free_this(this.span);
        }
        crate::strict_calls::expr_rules(self, expr);
        match expr {
            Expr::Arrow(_) => {
                self.functions += 1;
                walk_expr(self, expr);
                self.functions -= 1;
            }
            Expr::Object(object) => {
                let known = self.accessors.len();
                self.accessors.extend(object.props.iter().filter_map(accessor));
                self.class_members.push(self.functions);
                self.object_members.push(true);
                walk_expr(self, expr);
                self.accessors.truncate(known);
                self.object_members.pop();
                self.class_members.pop();
            }
            // A function expression a class field holds is no method of the class.
            Expr::Fn(_) if self.object_members.last() == Some(&false) => {
                self.class_members.push(usize::MAX);
                self.object_members.push(false);
                walk_expr(self, expr);
                self.object_members.pop();
                self.class_members.pop();
            }
            Expr::TsSatisfies(satisfies) => {
                self.expr(&satisfies.expr);
                self.satisfies += 1;
                self.ts_type(&satisfies.type_ann);
                self.satisfies -= 1;
            }
            _ => walk_expr(self, expr),
        }
    }
}

impl Rules<'_> {
    /// Whether the module declares a type named `name` at its top level.
    fn declares_type(&self, name: &str) -> bool {
        let Some(module) = self.program.module(self.file) else { return false };
        module.ast.body.iter().any(|item| {
            let decl = match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
                _ => return false,
            };
            match decl {
                Decl::TsInterface(i) => &*i.id.sym == name,
                Decl::TsTypeAlias(a) => &*a.id.sym == name,
                Decl::Class(c) => &*c.ident.sym == name,
                _ => false,
            }
        })
    }
}

/// An expression without the parentheses and assertions around it.
pub(crate) fn strip(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(paren) => strip(&paren.expr),
        Expr::TsNonNull(e) => strip(&e.expr),
        _ => expr,
    }
}

/// How a thrown primitive is named: "a string", "a number" and so on; `None` for any other type.
fn primitive_name(types: &Interner, ty: TypeId) -> Option<&'static str> {
    match types.get(ty) {
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some("a string"),
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => Some("a number"),
        Type::Boolean | Type::BooleanLiteral(_) => Some("a boolean"),
        Type::BigInt | Type::BigIntLiteral(_) => Some("a bigint"),
        Type::Symbol => Some("a symbol"),
        Type::Null => Some("null"),
        Type::Undefined | Type::Void => Some("undefined"),
        _ => None,
    }
}

/// Whether `expr` is `null` or `undefined` written as such.
pub(crate) fn is_nullish_literal(expr: &Expr) -> bool {
    match strip(expr) {
        Expr::Lit(Lit::Null(_)) => true,
        Expr::Ident(ident) => &*ident.sym == "undefined",
        Expr::Unary(unary) => unary.op == UnaryOp::Void,
        _ => false,
    }
}

/// Whether `op` is `==` or `!=`.
pub(crate) fn is_loose(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::EqEq | BinaryOp::NotEq)
}

/// The target member of an assignment, if it is one.
pub(crate) fn assigned_member(target: &AssignTarget) -> Option<&rtc_swc::ast::MemberExpr> {
    match target {
        AssignTarget::Simple(SimpleAssignTarget::Member(member)) => Some(member),
        _ => None,
    }
}

/// Whether `callee` is `import`.
pub(crate) fn is_import(callee: &Callee) -> bool {
    matches!(callee, Callee::Import(_))
}

/// Whether a function is a standard decorator: one of its parameters is a `Class…DecoratorContext`.
fn is_decorator(function: &Function) -> bool {
    function.params.iter().any(|param| {
        let Pat::Ident(binding) = &param.pat else { return false };
        binding.type_ann.as_ref().is_some_and(|ann| {
            matches!(ann.type_ann.as_ref(), TsType::TsTypeRef(r)
                if matches!(&r.type_name, TsEntityName::Ident(n) if n.sym.starts_with("Class") && n.sym.ends_with("DecoratorContext")))
        })
    })
}

/// The name a qualified name starts with: `a` of `a.b.c`.
fn leftmost(name: &TsEntityName) -> Option<&rtc_swc::ast::Ident> {
    match name {
        TsEntityName::Ident(ident) => Some(ident),
        TsEntityName::TsQualifiedName(qualified) => leftmost(&qualified.left),
    }
}
