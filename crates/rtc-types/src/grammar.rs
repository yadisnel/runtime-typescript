//! Grammar errors the official compiler reports while it checks: empty type parameter and argument
//! lists (TS1098, TS1099), an empty `extends` list (TS1097), a setter's optional parameter (TS1051), a reserved word
//! as an enum's name (TS1359), the export of a name that is no declaration (TS2661), a `let` or `const` that
//! redeclares a `catch` binding (TS2492), a `this` parameter on an accessor (TS2784), the type `this` in a
//! constructor's parameters (TS2526) and a rest parameter whose type is no list (TS2370).

use rtc_swc::ast::{
    CatchClause, Constructor, Decl, Expr, Function, Ident, Lit, ObjectLit, ParamOrTsParamProp, Pat, Prop, PropOrSpread,
    RestPat, Stmt, TsEnumDecl, TsInterfaceDecl, TsParamPropParam, TsType, TsTypeParamDecl, TsTypeParamInstantiation,
    VarDeclKind,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};
use crate::walk::{Visit, walk_stmt};

/// The names an export list cannot take unless the module declares them: `undefined` and the primitive types.
const NOT_EXPORTABLE: [&str; 11] =
    ["any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "undefined", "unknown", "void"];

/// The words an enum cannot take as its name.
const RESERVED_ENUM_NAMES: [&str; 5] = ["void", "null", "true", "false", "this"];

impl Checker {
    /// TS1099 for `f<>()`, at its `<`.
    pub(crate) fn check_type_arguments(&mut self, args: Option<&TsTypeParamInstantiation>) {
        if let Some(args) = args.filter(|a| a.params.is_empty()) {
            self.report_official(1099, args.span, "Type argument list cannot be empty.".to_owned());
        }
    }

    /// TS1098 for `class C<> {}`, at its `<`.
    pub(crate) fn check_type_parameters(&mut self, params: Option<&TsTypeParamDecl>) {
        if let Some(params) = params.filter(|p| p.params.is_empty()) {
            self.report_official(1098, params.span, "Type parameter list cannot be empty.".to_owned());
        }
    }

    /// TS1097 for `interface I extends { }`, just after its `extends`.
    pub(crate) fn check_extends_list(&mut self, interface: &TsInterfaceDecl) {
        if !interface.extends.is_empty() {
            return;
        }
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        // The search starts after the type parameters, whose constraints say `extends` too.
        let after = interface.type_params.as_ref().map_or(interface.id.span.hi, |p| p.span.hi);
        let (from, to) =
            (crate::binder::offset(after) as usize, crate::binder::offset(interface.body.span.lo) as usize);
        let Some(found) = text.get(from..to).and_then(|between| between.find("extends")) else { return };
        let end = after.0 + u32::try_from(found + "extends".len()).unwrap_or(0);
        let at = Span { lo: BytePos(end), hi: BytePos(end) };
        self.report_official(1097, at, "'extends' list cannot be empty.".to_owned());
    }

    /// TS1051 for a setter whose parameter is optional.
    pub(crate) fn check_setter_parameter(&mut self, param: &Pat) {
        if let Pat::Ident(binding) = param
            && binding.id.optional
        {
            // At its `?`, just after the name.
            let question = binding.id.span.hi;
            let at = Span { lo: question, hi: question + BytePos(1) };
            let message = "A 'set' accessor cannot have an optional parameter.".to_owned();
            self.report_official(1051, at, message);
        }
    }

    /// TS1359 for an enum named with a reserved word (`enum void {}`).
    pub(crate) fn check_enum_name(&mut self, decl: &TsEnumDecl) {
        let name = &*decl.id.sym;
        if RESERVED_ENUM_NAMES.contains(&name) {
            let message = format!("Identifier expected. '{name}' is a reserved word that cannot be used here.");
            self.report_official(1359, decl.id.span, message);
        }
    }

    /// TS2661 for `export { undefined }` or `export { string }`: a global value or a primitive type's name is no
    /// declaration of the module.
    pub(crate) fn check_exported_global(&mut self, ident: &Ident) -> bool {
        let name = &*ident.sym;
        if !NOT_EXPORTABLE.contains(&name) || self.lookup(name).is_some() || self.lookup_type_name(name).is_some() {
            return false;
        }
        let message = format!("Cannot export '{name}'. Only local declarations can be exported from a module.");
        self.report_official(2661, ident.span, message);
        true
    }
}

impl Checker {
    /// TS1355: `as const` applies to a literal (a string, a number, a boolean, a template, an array or an object
    /// literal, a negative number) or a reference to an enum member.
    pub(crate) fn check_const_assertion(&mut self, expr: &Expr, ty: TypeId) {
        use rtc_swc::ast::{Expr, Lit, UnaryOp};
        let valid = match crate::flow::unparenthesized(expr) {
            Expr::Lit(Lit::Str(_) | Lit::Num(_) | Lit::Bool(_) | Lit::BigInt(_))
            | Expr::Tpl(_)
            | Expr::Array(_)
            | Expr::Object(_) => true,
            Expr::Unary(unary) => {
                unary.op == UnaryOp::Minus && matches!(unary.arg.as_ref(), Expr::Lit(Lit::Num(_) | Lit::BigInt(_)))
            }
            Expr::Member(_) => matches!(self.types.get(ty), Type::EnumMember { .. }),
            _ => false,
        };
        if !valid {
            let message = "A 'const' assertion can only be applied to references to enum members, or string, number, boolean, array, or object literals.";
            self.report_official(1355, expr.span(), message.to_owned());
        }
    }

    /// The type written for a rest parameter, which takes a list: TS2370 for any other.
    pub(crate) fn rest_parameter(&mut self, rest: &RestPat) -> TypeId {
        let Some(annotation) = &rest.type_ann else { return well_known::ERROR };
        let ty = self.resolve(&annotation.type_ann);
        let list = self.types.intern(Type::Array { element: well_known::ERROR, readonly: true });
        // An `infer` in that place only takes lists.
        let is_inferred = matches!(annotation.type_ann.as_ref(), TsType::TsInferType(_));
        if matches!(rest.arg.as_ref(), Pat::Ident(_)) && !is_inferred && !self.assignable(ty, list) {
            let at = Span { lo: rest.dot3_token.lo, hi: rest.span.hi };
            self.report_official(2370, at, "A rest parameter must be of an array type.".to_owned());
        }
        ty
    }

    /// TS2463 at each destructured parameter marked optional in a function with a body.
    pub(crate) fn check_optional_patterns(&mut self, params: &[&Pat], has_body: bool) {
        for pat in params.iter().filter(|_| has_body) {
            let optional = match pat {
                Pat::Array(array) => array.optional,
                Pat::Object(object) => object.optional,
                _ => false,
            };
            if optional {
                let message = "A binding pattern parameter cannot be optional in an implementation signature.";
                self.report_official(2463, pat.span(), message.to_owned());
            }
        }
    }

    /// The errors of the import attributes `with` of a module's name at `source`: TS2857 at the `with` of a type-only
    /// import or export, which loads nothing, TS2322 there when a value is no string, and TS2858 at each value that is
    /// not written as one.
    pub(crate) fn check_import_attributes(&mut self, type_only: bool, with: Option<&ObjectLit>, source: Span) {
        let Some(attributes) = with else { return };
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        let (from, to) =
            (crate::binder::offset(source.hi) as usize, crate::binder::offset(attributes.span.lo) as usize);
        let Some(found) = text.get(from..to).and_then(|between| between.find("with")) else { return };
        let lo = source.hi.0 + u32::try_from(found).unwrap_or(0);
        let at = Span { lo: BytePos(lo), hi: BytePos(lo + 4) };
        let mut fits = true;
        for value in attributes.props.iter().filter_map(attribute_value) {
            let ty = self.check_expr(value, None);
            fits &= self.assignable(ty, well_known::STRING);
            if !matches!(value, Expr::Lit(Lit::Str(_))) {
                let message = "Import attribute values must be string literal expressions.".to_owned();
                self.report_official(2858, value.span(), message);
            }
        }
        if !fits {
            let given = self.check_expr(&Expr::Object(attributes.clone()), None);
            let shown = self.types.display(given);
            let message = format!("Type '{shown}' is not assignable to type 'ImportAttributes'.");
            self.report_official(2322, at, message);
        }
        if type_only {
            let message = "Import attributes cannot be used with type-only imports or exports.".to_owned();
            self.report_official(2857, at, message);
        }
    }

    /// TS2492 at each name a `let` or `const` of a `catch` block declares again from its binding.
    pub(crate) fn check_catch_redeclarations(&mut self, handler: &CatchClause) {
        let Some(param) = &handler.param else { return };
        let mut bound = Vec::new();
        crate::patterns::pattern_names(param, &mut bound);
        for stmt in &handler.body.stmts {
            let Stmt::Decl(Decl::Var(var)) = stmt else { continue };
            if var.kind == VarDeclKind::Var {
                continue;
            }
            let mut names = Vec::new();
            for declarator in &var.decls {
                crate::patterns::pattern_names(&declarator.name, &mut names);
            }
            for (name, span) in names.into_iter().filter(|(n, _)| bound.iter().any(|(b, _)| b == n)) {
                self.report_official(2492, span, format!("Cannot redeclare identifier '{name}' in catch clause."));
            }
        }
    }

    /// TS2784 at the `this` parameter of a getter or a setter.
    pub(crate) fn check_accessor_this(&mut self, function: &Function) {
        if let Some(this) = &function.this_param {
            let message = "'get' and 'set' accessors cannot declare 'this' parameters.".to_owned();
            self.report_official(2784, this.this_span, message);
        }
    }

    /// TS2408 at each `return` of a setter that gives a value, and TS1095 at its name, `key`, for a return type.
    pub(crate) fn check_setter_returns(&mut self, function: &Function, key: Span) {
        if function.return_type.is_some() {
            self.report_official(1095, key, "A 'set' accessor cannot have a return type annotation.".to_owned());
        }
        let mut found = GivenValues(Vec::new());
        function.body.iter().flat_map(|body| &body.stmts).for_each(|stmt| found.stmt(stmt));
        for at in found.0 {
            self.report_official(2408, at, "Setters cannot return a value.".to_owned());
        }
    }

    /// TS2526 at each `this` type in a constructor's parameters, where no instance exists yet.
    pub(crate) fn check_constructor_this_types(&mut self, constructor: &Constructor) {
        let mut finder = ThisTypes(Vec::new());
        for param in &constructor.params {
            let annotation = match param {
                ParamOrTsParamProp::Param(param) => pat_annotation(&param.pat),
                ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
                    TsParamPropParam::Ident(binding) => binding.type_ann.as_deref(),
                    TsParamPropParam::Assign(assign) => pat_annotation(&assign.left),
                },
            };
            if let Some(annotation) = annotation {
                Visit::ts_type(&mut finder, &annotation.type_ann);
            }
        }
        for span in finder.0 {
            let message = "A 'this' type is available only in a non-static member of a class or interface.".to_owned();
            self.report_official(2526, span, message);
        }
    }
}

/// The annotation of a parameter's binding.
fn pat_annotation(pat: &Pat) -> Option<&rtc_swc::ast::TsTypeAnn> {
    match pat {
        Pat::Ident(binding) => binding.type_ann.as_deref(),
        Pat::Array(array) => array.type_ann.as_deref(),
        Pat::Object(object) => object.type_ann.as_deref(),
        Pat::Assign(assign) => pat_annotation(&assign.left),
        _ => None,
    }
}

/// The places of the `this` types in a type.
struct ThisTypes(Vec<Span>);

impl<'a> Visit<'a> for ThisTypes {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsThisType(this) = ty {
            self.0.push(this.span);
        }
        crate::walk::walk_type(self, ty);
    }
}

/// The `return` statements of a body that give a value, outside the functions in it.
struct GivenValues(Vec<Span>);

impl<'a> Visit<'a> for GivenValues {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(returned) = stmt
            && returned.arg.is_some()
        {
            self.0.push(returned.span);
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn function(&mut self, _: &'a Function) {}
}

/// The value of an import attribute.
fn attribute_value(prop: &PropOrSpread) -> Option<&Expr> {
    let PropOrSpread::Prop(prop) = prop else { return None };
    match prop.as_ref() {
        Prop::KeyValue(pair) => Some(&pair.value),
        _ => None,
    }
}
