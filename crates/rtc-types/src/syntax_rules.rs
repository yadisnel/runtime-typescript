//! Errors the shape of the tree alone decides, found in one walk of a module: a mapped type without the
//! type of its properties (TS7039), a type declared as the whole body of an `if` or a loop (TS1156), a decorator on a
//! static block (TS1206), a modifier `static` written twice (TS1434), a module named with a string outside a
//! declaration file (TS1035), a property read of `f<T>` (TS1477), a type parameter named `in` (TS1359) or as a type of
//! the language (TS2368), a type declared in a function under the name of one of its type parameters (TS2300 and TS2567),
//! the class's type parameters in the expression it extends (TS2562), a label on a declaration (TS1344), `import type defer * as ns` (TS1005 and TS1434) and a parameter that a call must give after one it may leave out (TS1016).

use rtc_swc::ast::{
    ArrowFunctionBody, Class, ClassMember, Decl, Expr, Function, ImportDecl, ImportPhase, ImportSpecifier, Lit, Module,
    ObjectPatProp, ParamOrTsParamProp, Pat, Stmt, TsEntityName, TsFnOrConstructorType, TsFnParam, TsModuleName,
    TsParamPropParam, TsType, TsTypeElement, TsTypeParamDecl, TsTypeQueryExpr,
};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::{Checker, offset};
use crate::merging::ENUM_CLASH;
use crate::walk::{
    Visit, walk_class, walk_decl, walk_expr, walk_function, walk_module, walk_stmt, walk_type, walk_type_element,
    walk_type_params,
};

/// The errors the official compiler gives while it reads the text: with one of them it gives no others.
const PARSE_ERRORS: [u32; 4] = [1005, 1359, 1434, 1477];

/// The types of the language, whose names no type parameter takes.
const LANGUAGE_TYPES: [&str; 11] =
    ["any", "unknown", "never", "number", "bigint", "boolean", "string", "symbol", "void", "object", "undefined"];

/// The places that name one of the type parameters `names`.
struct ParameterUses<'a> {
    names: Vec<&'a str>,
    found: Vec<Span>,
}

impl<'a> Visit<'a> for ParameterUses<'a> {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeRef(reference) = ty
            && let TsEntityName::Ident(name) = &reference.type_name
            && self.names.contains(&&*name.sym)
        {
            self.found.push(name.span);
        }
        walk_type(self, ty);
    }
}

/// The names that `typeof` reads.
#[derive(Default)]
struct ValuesRead(Vec<String>);

impl<'a> Visit<'a> for ValuesRead {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeQuery(query) = ty
            && let TsTypeQueryExpr::TsEntityName(name) = &query.expr_name
        {
            self.0.push(crate::type_names::leftmost(name).sym.to_string());
        }
        walk_type(self, ty);
    }
}

/// The patterns among the parameters of a signature.
fn signature_patterns(params: &[TsFnParam]) -> Vec<Pat> {
    let pattern = |param: &TsFnParam| match param {
        TsFnParam::Array(array) => Some(Pat::Array(array.clone())),
        TsFnParam::Object(object) => Some(Pat::Object(object.clone())),
        TsFnParam::Ident(_) | TsFnParam::Rest(_) => None,
    };
    params.iter().filter_map(pattern).collect()
}

/// What a call does with a parameter.
enum Need {
    Required,
    /// Marked with `?`.
    Optional,
    /// With a value of its own, or the rest.
    Other,
}

/// What a call does with the parameter `pat`, and the place of its name.
fn ordered(pat: &Pat) -> (Need, Span) {
    let needed = |optional: bool| if optional { Need::Optional } else { Need::Required };
    match pat {
        Pat::Ident(name) => (needed(name.id.optional), name.id.span),
        Pat::Array(array) => (needed(array.optional), array.span),
        Pat::Object(object) => (needed(object.optional), object.span),
        _ => (Need::Other, pat.span()),
    }
}

fn signature_parameter(param: &TsFnParam) -> (Need, Span) {
    match param {
        TsFnParam::Ident(name) => ordered(&Pat::Ident(name.clone())),
        TsFnParam::Array(array) => ordered(&Pat::Array(array.clone())),
        TsFnParam::Object(object) => ordered(&Pat::Object(object.clone())),
        TsFnParam::Rest(rest) => (Need::Other, rest.span),
    }
}

fn constructor_parameter(param: &ParamOrTsParamProp) -> (Need, Span) {
    match param {
        ParamOrTsParamProp::Param(param) => ordered(&param.pat),
        ParamOrTsParamProp::TsParamProp(property) => match &property.param {
            TsParamPropParam::Ident(name) => ordered(&Pat::Ident(name.clone())),
            TsParamPropParam::Assign(assign) => (Need::Other, assign.span),
        },
    }
}

/// The names `pat` gives to properties, each with that of its property and its place.
fn renamings(pat: &Pat, out: &mut Vec<(String, String, Span)>) {
    match pat {
        Pat::Array(array) => array.elems.iter().flatten().for_each(|element| renamings(element, out)),
        Pat::Assign(assign) => renamings(&assign.left, out),
        Pat::Rest(rest) => renamings(&rest.arg, out),
        Pat::Object(object) => {
            for prop in &object.props {
                let ObjectPatProp::KeyValue(pair) = prop else { continue };
                let value = if let Pat::Assign(assign) = pair.value.as_ref() { &assign.left } else { &pair.value };
                match (value.as_ref(), crate::classes::prop_name(&pair.key)) {
                    (Pat::Ident(name), Some(key)) => out.push((key, name.id.sym.to_string(), name.id.span)),
                    (Pat::Ident(_), None) => {}
                    (inner, _) => renamings(inner, out),
                }
            }
        }
        _ => {}
    }
}

/// An error of the walk: its official number, its place and its message.
type Found = (u32, Span, String);

/// The walk, with the text of the module, which keeps what the tree leaves out.
struct Rules<'t> {
    text: &'t str,
    ambient: bool,
    found: Vec<Found>,
    /// The errors of the regular expressions, which hide no other.
    expressions: Vec<Found>,
}

impl Checker {
    /// Reports the errors of the module's shape.
    pub(crate) fn check_syntax_rules(&mut self, module: &Module) {
        let text = self.modules.get(self.file).map(|m| m.text.clone()).unwrap_or_default();
        let mut rules = Rules { text: &text, ambient: self.ambient, found: Vec::new(), expressions: Vec::new() };
        module.body.iter().filter_map(crate::modules::as_import).for_each(|import| rules.deferred_type_import(import));
        walk_module(&mut rules, module);
        for (official, span, message) in rules.expressions {
            self.report_official(official, span, message);
        }
        for (official, span, message) in rules.found {
            if PARSE_ERRORS.contains(&official) {
                self.declared.parse_errors.insert((self.file, offset(span.lo), official));
            }
            self.report_official(official, span, message);
        }
    }
}

impl<'a> Visit<'a> for Rules<'_> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::If(branch) => {
                self.lone_body(&branch.cons);
                branch.alt.iter().for_each(|alt| self.lone_body(alt));
            }
            Stmt::While(looping) => self.lone_body(&looping.body),
            Stmt::DoWhile(looping) => self.lone_body(&looping.body),
            Stmt::For(looping) => self.lone_body(&looping.body),
            Stmt::ForOf(looping) => self.lone_body(&looping.body),
            Stmt::ForIn(looping) => self.lone_body(&looping.body),
            Stmt::Labeled(labeled) if matches!(*labeled.body, Stmt::Decl(_)) => {
                self.report(1344, labeled.label.span, "A label is not allowed here.");
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::TsModule(module) = decl
            && let TsModuleName::Str(name) = &module.id
            && !module.declare
            && !self.ambient
        {
            self.report(1035, name.span, "Only ambient modules can use quoted names.");
        }
        if let Decl::TsModule(module) = decl
            && module.global
            && !module.declare
            && !self.ambient
        {
            let message = "Augmentations for the global scope should have 'declare' modifier unless they appear in already ambient context.";
            self.report(2670, module.id.span(), message);
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Member(member) = expr
            && let Expr::TsInstantiation(instantiation) = member.obj.as_ref()
        {
            let message = "An instantiation expression cannot be followed by a property access.";
            self.report(1477, instantiation.type_args.span, message);
        }
        if let Expr::Arrow(arrow) = expr {
            arrow.params.iter().for_each(|param| self.optional_default(param));
            self.parameter_order(arrow.params.iter().map(ordered));
        }
        if let Expr::Arrow(arrow) = expr
            && let ArrowFunctionBody::FunctionBody(body) = arrow.body.as_ref()
        {
            self.hidden_parameters(arrow.type_params.as_deref(), &body.stmts);
        }
        if let Expr::Lit(Lit::Regex(literal)) = expr
            && let Some(text) = self.text.get(offset(literal.span.lo) as usize..offset(literal.span.hi) as usize)
        {
            self.expressions.extend(crate::regex_grammar::errors(text, literal.span.lo));
        }
        walk_expr(self, expr);
    }

    fn function(&mut self, function: &'a Function) {
        if let Some(body) = &function.body {
            self.hidden_parameters(function.type_params.as_deref(), &body.stmts);
        } else if !self.ambient {
            let mut read = ValuesRead::default();
            walk_function(&mut read, function);
            self.unused_renamings(function.params.iter().map(|p| &p.pat), &read.0);
        }
        self.parameter_order(function.params.iter().map(|param| ordered(&param.pat)));
        walk_function(self, function);
    }

    fn class(&mut self, class: &'a Class) {
        for member in &class.body {
            if let ClassMember::Constructor(constructor) = member {
                self.parameter_order(constructor.params.iter().map(constructor_parameter));
            }
        }
        self.class_members(class);
        self.base_parameters(class);
        self.heritage_lists(class);
        walk_class(self, class);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        let params = match member {
            TsTypeElement::TsMethodSignature(m) => m.params.as_slice(),
            TsTypeElement::TsCallSignatureDecl(c) => c.params.as_slice(),
            TsTypeElement::TsConstructSignatureDecl(c) => c.params.as_slice(),
            TsTypeElement::TsSetterSignature(s) => std::slice::from_ref(&s.param),
            _ => &[],
        };
        let mut read = ValuesRead::default();
        walk_type_element(&mut read, member);
        self.unused_renamings(signature_patterns(params).iter(), &read.0);
        self.parameter_order(params.iter().map(signature_parameter));
        walk_type_element(self, member);
    }

    fn type_params(&mut self, params: &'a TsTypeParamDecl) {
        for param in params.params.iter().filter(|param| &*param.name.sym == "in") {
            let message = "Identifier expected. 'in' is a reserved word that cannot be used here.";
            self.report(1359, param.name.span, message);
        }
        for param in params.params.iter().filter(|param| LANGUAGE_TYPES.contains(&&*param.name.sym)) {
            let message = format!("Type parameter name cannot be '{}'.", param.name.sym);
            self.report(2368, param.name.span, &message);
        }
        walk_type_params(self, params);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsMappedType(mapped) = ty
            && mapped.type_ann.is_none()
        {
            self.report(7039, mapped.span, "Mapped object type implicitly has an 'any' template type.");
        }
        if let TsType::TsFnOrConstructorType(function) = ty {
            let params = match function {
                TsFnOrConstructorType::TsFnType(f) => &f.params,
                TsFnOrConstructorType::TsConstructorType(c) => &c.params,
            };
            let mut read = ValuesRead::default();
            walk_type(&mut read, ty);
            self.unused_renamings(signature_patterns(params).iter(), &read.0);
            self.parameter_order(params.iter().map(signature_parameter));
        }
        walk_type(self, ty);
    }
}

impl<'t> Rules<'t> {
    fn report(&mut self, official: u32, span: Span, message: &str) {
        self.found.push((official, span, message.to_owned()));
    }

    /// TS1016 at the first parameter that a call must give after one that it may leave out.
    fn parameter_order(&mut self, params: impl Iterator<Item = (Need, Span)>) {
        let mut can_end = false;
        for (need, name) in params {
            match need {
                Need::Optional => can_end = true,
                Need::Required if can_end => {
                    return self.report(1016, name, "A required parameter cannot follow an optional parameter.");
                }
                Need::Required | Need::Other => {}
            }
        }
    }

    /// The type parameters of a function whose body declares a type of the same name, which share the function's names:
    /// TS2300 at both, and TS2567 when it is an enum.
    fn hidden_parameters(&mut self, params: Option<&TsTypeParamDecl>, body: &[Stmt]) {
        for param in params.iter().flat_map(|params| &params.params) {
            let named = body.iter().filter_map(|stmt| match stmt {
                Stmt::Decl(Decl::TsInterface(i)) => Some((&i.id, false)),
                Stmt::Decl(Decl::TsTypeAlias(a)) => Some((&a.id, false)),
                Stmt::Decl(Decl::Class(c)) => Some((&c.ident, false)),
                Stmt::Decl(Decl::TsEnum(e)) => Some((&e.id, true)),
                _ => None,
            });
            let hiding: Vec<_> = named.filter(|(name, _)| name.sym == param.name.sym).collect();
            for (name, is_enum) in hiding {
                let duplicate = format!("Duplicate identifier '{}'.", name.sym);
                let (official, message) = if is_enum { (2567, ENUM_CLASH) } else { (2300, duplicate.as_str()) };
                self.report(official, param.name.span, message);
                self.report(official, name.span, message);
            }
        }
    }

    /// TS1156 at the name of a type declared as the whole body of a branch or a loop, where no block holds it.
    fn lone_body(&mut self, body: &Stmt) {
        let (kind, name) = match body {
            Stmt::Decl(Decl::TsTypeAlias(alias)) => ("type", alias.id.span),
            Stmt::Decl(Decl::TsInterface(interface)) => ("interface", interface.id.span),
            _ => return,
        };
        self.report(1156, name, &format!("'{kind}' declarations can only be declared inside a block."));
    }

    /// TS1206 at the first decorator of a static block, and TS1434 at a second `static` of a member.
    fn class_members(&mut self, class: &Class) {
        let header = [
            class.decorators.last().map(Spanned::span),
            class.super_class.as_ref().map(Spanned::span),
            class.super_type_params.as_ref().map(|p| p.span),
            class.implements.last().map(|i| i.span),
        ];
        let mut end = header.into_iter().flatten().map(|s| s.hi).chain([class.span.lo]).max().unwrap_or(class.span.lo);
        for member in &class.body {
            let span = member.span();
            if let ClassMember::StaticBlock(block) = member
                && let Some(at) = self.words(end, block.body.span.lo).into_iter().find(|(word, _)| *word == "@")
            {
                self.report(1206, at.1, "Decorators are not valid here.");
            }
            if let Some(key) = member_key(member) {
                self.repeated_static(end.max(span.lo), key.lo);
            }
            end = span.hi;
        }
    }

    /// TS1009 for a comma after the last type of `extends` or `implements`, and TS1097 for an `implements` without one.
    fn heritage_lists(&mut self, class: &Class) {
        let base = class.super_type_params.as_ref().map(|p| p.span).or(class.super_class.as_ref().map(Spanned::span));
        let from = base.map_or(class.span.lo, |base| base.hi);
        let body_start = class.body.first().map_or(class.span.hi, |member| member.span().lo);
        let first = class.implements.first().map_or(body_start, |i| i.span.lo);
        let header = self.words(from, first);
        if let (Some(_), Some((",", at))) = (base, header.first()) {
            self.report(1009, *at, "Trailing comma not allowed.");
        }
        let Some(last) = class.implements.last() else {
            if let Some((_, at)) = header.iter().find(|(word, _)| *word == "implements").filter(|_| base.is_some()) {
                self.report(1097, Span { lo: at.hi, hi: at.hi }, "'implements' list cannot be empty.");
            }
            return;
        };
        if let Some((",", at)) = self.words(last.span.hi, body_start).first() {
            self.report(1009, *at, "Trailing comma not allowed.");
        }
    }

    /// TS1015 for a parameter of an arrow with both a question mark and a default.
    fn optional_default(&mut self, param: &Pat) {
        if let Pat::Assign(assign) = param
            && let Pat::Ident(name) = assign.left.as_ref()
            && name.id.optional
        {
            self.report(1015, name.id.span, "Parameter cannot have question mark and initializer.");
        }
    }

    /// TS2842 for the names that a signature without a body gives the properties it takes apart and does not read.
    fn unused_renamings<'p>(&mut self, params: impl Iterator<Item = &'p Pat>, read: &[String]) {
        for param in params {
            let mut renamed = Vec::new();
            renamings(param, &mut renamed);
            for (key, name, at) in renamed.into_iter().filter(|(_, name, _)| !read.contains(name)) {
                let message = format!(
                    "'{name}' is an unused renaming of '{key}'. Did you intend to use it as a type annotation?"
                );
                self.report(2842, at, &message);
            }
        }
    }

    /// TS2562 for the class's own type parameters in the expression it extends, which is evaluated once for all of them.
    fn base_parameters(&mut self, class: &Class) {
        let (Some(base), Some(params)) = (&class.super_class, &class.type_params) else { return };
        let names = params.params.iter().map(|param| &*param.name.sym).collect();
        let mut uses = ParameterUses { names, found: Vec::new() };
        uses.expr(base);
        for at in uses.found {
            self.report(2562, at, "Base class expressions cannot reference class type parameters.");
        }
    }

    /// The modifiers between two places of a member: from the last decorator's end on, words alone.
    fn repeated_static(&mut self, from: BytePos, to: BytePos) {
        let words = self.words(from, to);
        let mut modifiers = words.iter().rev().take_while(|(word, _)| is_modifier(word)).collect::<Vec<_>>();
        modifiers.reverse();
        if let Some((_, second)) = modifiers.iter().filter(|(word, _)| *word == "static").nth(1) {
            self.report(1434, *second, "Unexpected keyword or identifier.");
        }
    }

    /// `import type defer * as ns from "m"`: the official compiler reads `type` as an import of types whose name is
    /// `defer`, and stops at the `*`, at the name and at the `from` after it.
    fn deferred_type_import(&mut self, import: &ImportDecl) {
        let [ImportSpecifier::Namespace(namespace)] = import.specifiers.as_slice() else { return };
        if !import.type_only || import.phase != ImportPhase::Defer {
            return;
        }
        let star = self.words(import.span.lo, namespace.local.span.lo).into_iter().find(|(word, _)| *word == "*");
        let from = self.words(namespace.local.span.hi, import.src.span.lo).into_iter().next();
        if let (Some((_, star)), Some((_, from))) = (star, from) {
            self.report(1005, star, "'=' expected.");
            self.report(1005, namespace.local.span, "';' expected.");
            self.report(1434, from, "Unexpected keyword or identifier.");
        }
    }

    /// The words and the other characters of the text between two places, comments and spaces left out.
    fn words(&self, from: BytePos, to: BytePos) -> Vec<(&'t str, Span)> {
        let start = offset(from) as usize;
        let text = self.text.get(start..offset(to) as usize).unwrap_or_default();
        let place = |at: usize| BytePos(from.0 + u32::try_from(at).unwrap_or(0));
        let mut out = Vec::new();
        let mut at = 0;
        while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
            let length = if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if rest.starts_with("/*") {
                rest.find("*/").map_or(rest.len(), |end| end + 2)
            } else {
                let word = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
                let length = word.max(rest.chars().next().map_or(1, char::len_utf8));
                if !rest.starts_with(char::is_whitespace) {
                    out.push((&rest[..length], Span { lo: place(at), hi: place(at + length) }));
                }
                length
            };
            at += length;
        }
        out
    }
}

/// Where the key of a member that takes modifiers is.
fn member_key(member: &ClassMember) -> Option<Span> {
    Some(match member {
        ClassMember::Method(method) => method.key.span(),
        ClassMember::PrivateMethod(method) => method.key.span,
        ClassMember::ClassProp(prop) => prop.key.span(),
        ClassMember::PrivateProp(prop) => prop.key.span,
        ClassMember::AutoAccessor(accessor) => accessor.key.span(),
        _ => return None,
    })
}

/// Whether `word` is a modifier of a class member, or what may stand between its modifiers and its name.
fn is_modifier(word: &str) -> bool {
    const MODIFIERS: [&str; 13] = [
        "static",
        "public",
        "private",
        "protected",
        "readonly",
        "abstract",
        "override",
        "declare",
        "async",
        "accessor",
        "get",
        "set",
        "*",
    ];
    MODIFIERS.contains(&word)
}
