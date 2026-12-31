//! The declarations of a module of the standard library: what the official TypeScript compiler and the
//! editors read in `.rt/types/`. The library writes the type of all it exports, so they come from its text alone, with
//! the comments that the editors show.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{
    Accessibility, ArrowExpr, AssignOp, AssignTarget, Class, ClassMember, Constructor, Decl, EsReserved,
    ExportSpecifier, Expr, Function, IdentName, Lit, MemberProp, MethodKind, Module, ModuleDecl, ModuleExportName,
    ModuleItem, ParamOrTsParamProp, Pat, Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, Str, TsParamProp,
    TsParamPropParam, TsTypeAnn, UnaryOp, VarDecl, VarDeclKind,
};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::parse::{FileKind, parse_file};

/// The first position that the parser gives.
const FIRST: u32 = 1;
const EXTENSIONS: [&str; 2] = [".ts", ".tsx"];
/// The member that says that a class has private ones, as the official compiler writes it.
const HIDDEN: &str = "#private;";

/// The declarations of the module `text`, a file of the kind `kind`, or nothing when it is not a module that compiles.
#[must_use]
pub fn declarations(text: &str, kind: FileKind) -> Option<String> {
    let module = parse_file(text.as_bytes(), kind).program?;
    Some(Source(text).module(&module))
}

/// The text of a module.
#[derive(Clone, Copy)]
struct Source<'a>(&'a str);

/// The names of what was written without its body: the declaration with a body that follows is not for the callers.
#[derive(Default)]
struct Overloads(BTreeSet<String>);

impl Overloads {
    /// Whether the callers see the declaration of `name`.
    fn is_seen(&mut self, name: &str, has_body: bool) -> bool {
        if has_body {
            return !self.0.contains(name);
        }
        self.0.insert(name.to_owned());
        true
    }
}

/// The objects that `module` exports in a constant, as their properties.
fn exported_objects(module: &Module) -> impl Iterator<Item = &PropOrSpread> {
    let declared = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Var(variables) => Some(&variables.decls),
            _ => None,
        },
        _ => None,
    });
    let objects = declared.flatten().filter_map(|one| match one.init.as_deref() {
        Some(Expr::Object(object)) => Some(&object.props),
        _ => None,
    });
    objects.flatten()
}

/// The names of `module` that it exports with another name, or in an object: their declarations are of the callers too.
fn named_apart(module: &Module) -> BTreeSet<String> {
    let lists = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(named)) if named.src.is_none() => Some(&named.specifiers),
        _ => None,
    });
    let exported = lists.flatten().filter_map(|specifier| match specifier {
        ExportSpecifier::Named(named) => match &named.orig {
            ModuleExportName::Ident(name) => Some(name.sym.to_string()),
            ModuleExportName::Str(_) => None,
        },
        _ => None,
    });
    let in_objects = exported_objects(module).filter_map(|prop| match prop {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::Shorthand(name) => Some(name.sym.to_string()),
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    });
    exported.chain(in_objects).collect()
}

/// The members that statements of a module give to its functions, by the name of the function: `f.limit = 3;`.
type Given<'m> = BTreeMap<&'m str, Vec<(&'m IdentName, &'m Expr)>>;

/// The name, the member and the value of `f.limit = 3;`.
fn member_given(item: &ModuleItem) -> Option<(&str, &IdentName, &Expr)> {
    let ModuleItem::Stmt(Stmt::Expr(statement)) = item else { return None };
    let Expr::Assign(assign) = statement.expr.as_ref() else { return None };
    let AssignTarget::Simple(SimpleAssignTarget::Member(member)) = &assign.left else { return None };
    match (assign.op, member.obj.as_ref(), &member.prop) {
        (AssignOp::Assign, Expr::Ident(object), MemberProp::Ident(name)) => Some((&*object.sym, name, &assign.right)),
        _ => None,
    }
}

/// The declaration of `item`, whether the module exports it or not.
fn declaration(item: &ModuleItem) -> Option<&Decl> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => Some(&export.decl),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some(decl),
        _ => None,
    }
}

/// The members of the functions of `module` that its callers see.
fn members_given<'m>(module: &'m Module, apart: &BTreeSet<String>) -> Given<'m> {
    let functions = module.body.iter().filter_map(|item| match declaration(item) {
        Some(Decl::Fn(function))
            if matches!(item, ModuleItem::ModuleDecl(_)) || apart.contains(&*function.ident.sym) =>
        {
            Some(&*function.ident.sym)
        }
        _ => None,
    });
    let functions: BTreeSet<&str> = functions.collect();
    let mut given = Given::new();
    for (function, name, value) in module.body.iter().filter_map(member_given) {
        if functions.contains(function) {
            given.entry(function).or_default().push((name, value));
        }
    }
    given
}

fn place(position: BytePos) -> usize {
    position.0.saturating_sub(FIRST) as usize
}

fn keyword(accessibility: Option<Accessibility>) -> &'static str {
    match accessibility {
        Some(Accessibility::Private) => "private ",
        Some(Accessibility::Protected) => "protected ",
        Some(Accessibility::Public) | None => "",
    }
}

fn word(is_there: bool, word: &'static str) -> &'static str {
    if is_there { word } else { "" }
}

impl<'a> Source<'a> {
    fn of(self, span: Span) -> &'a str {
        &self.0[place(span.lo)..place(span.hi)]
    }

    /// Puts together the pieces that `write` gives, each with the comments before it.
    fn pieces<T>(
        self,
        (start, end): (usize, usize),
        parts: &[T],
        span: impl Fn(&T) -> Span,
        mut write: impl FnMut(&T) -> Option<String>,
    ) -> String {
        let (mut out, mut from) = (String::new(), start);
        for part in parts {
            let at = span(part);
            if let Some(text) = write(part) {
                out.push_str(&self.0[from..place(at.lo)]);
                out.push_str(&text);
            }
            from = place(at.hi);
        }
        out.push_str(&self.0[from..end]);
        out
    }

    fn module(self, module: &Module) -> String {
        let (mut overloads, apart) = (Overloads::default(), named_apart(module));
        let mut given = members_given(module, &apart);
        let write = |item: &ModuleItem| match member_given(item) {
            // The first statement stands for all those of its function.
            Some((function, ..)) => given.remove(function).map(|members| self.namespace(function, &members, module)),
            None => self.item(item, &apart, &mut overloads),
        };
        let body = self.pieces((0, self.0.len()), &module.body, Spanned::span, write);
        // Without it, a declaration that the module does not export would be of its callers too.
        format!("{}\n\nexport {{}};\n", body.trim())
    }

    fn item(self, item: &ModuleItem, apart: &BTreeSet<String>, overloads: &mut Overloads) -> Option<String> {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(self.with_path(import.span, &import.src)),
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(all)) => Some(self.with_path(all.span, &all.src)),
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(named)) => match &named.src {
                Some(src) => Some(self.with_path(named.span, src)),
                None => Some(self.of(named.span).to_owned()),
            },
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => {
                self.decl(&export.decl, overloads).map(|text| format!("export {text}"))
            }
            ModuleItem::ModuleDecl(other) => Some(self.of(other.span()).to_owned()),
            ModuleItem::Stmt(Stmt::Decl(decl @ Decl::Fn(function))) if apart.contains(&*function.ident.sym) => {
                self.decl(decl, overloads)
            }
            // The values that a module keeps for itself have no type that its callers name.
            ModuleItem::Stmt(Stmt::Decl(Decl::Fn(_) | Decl::Var(_) | Decl::Using(_))) => None,
            ModuleItem::Stmt(Stmt::Decl(decl)) => self.decl(decl, overloads),
            ModuleItem::Stmt(_) => None,
        }
    }

    /// The namespace that gives the function `name` its `members`. One named as a word of the language has another name
    /// inside it.
    fn namespace(self, name: &str, members: &[(&IdentName, &Expr)], module: &Module) -> String {
        let one = |(member, value): &(&IdentName, &Expr)| {
            let given = self.kind_in(value, module).map_or_else(String::new, |kind| format!(": {kind}"));
            let member = &*member.sym;
            if member.is_reserved() {
                format!("  let {member}_{given};\n  export {{ {member}_ as {member} }};\n")
            } else {
                format!("  export let {member}{given};\n")
            }
        };
        let is_function = |decl: &Decl| matches!(decl, Decl::Fn(function) if &*function.ident.sym == name);
        let is_exported =
            |item: &ModuleItem| matches!(item, ModuleItem::ModuleDecl(_)) && declaration(item).is_some_and(is_function);
        let export = word(module.body.iter().any(is_exported), "export ");
        format!("{export}declare namespace {name} {{\n{}}}", members.iter().map(one).collect::<String>())
    }

    /// The type of `value`, which may be the name of a constant or of a function of `module`.
    fn kind_in(self, value: &Expr, module: &Module) -> Option<String> {
        let Expr::Ident(name) = value else { return self.kind(value) };
        module.body.iter().filter_map(declaration).find_map(|decl| match decl {
            Decl::Fn(function) if function.ident.sym == name.sym => {
                Some(format!("{{ {} }}", self.signature(&function.function)))
            }
            Decl::Var(variables) => variables.decls.iter().find_map(|one| match &one.name {
                Pat::Ident(own) if own.id.sym == name.sym => {
                    let written = own.type_ann.as_ref().map(|written| self.of(written.type_ann.span()).to_owned());
                    written.or_else(|| self.kind(one.init.as_deref()?))
                }
                _ => None,
            }),
            _ => None,
        })
    }

    /// An import or an export without the extension of its path, which a file of declarations has not.
    fn with_path(self, span: Span, src: &Str) -> String {
        let text = self.of(span);
        let at = place(src.span.lo) - place(span.lo);
        let end = place(src.span.hi) - place(span.lo);
        let path = &text[at + 1..end - 1];
        let plain = EXTENSIONS.iter().find_map(|extension| path.strip_suffix(extension)).unwrap_or(path);
        format!("{}\"{plain}\"{}", &text[..at], &text[end..])
    }

    fn decl(self, decl: &Decl, overloads: &mut Overloads) -> Option<String> {
        match decl {
            Decl::Class(class) => {
                let kind = word(class.class.is_abstract, "abstract ");
                Some(format!("declare {kind}class {}", self.class(self.of(class.ident.span), &class.class)))
            }
            Decl::Fn(declared) => {
                let (name, function) = (self.of(declared.ident.span), &declared.function);
                let is_seen = overloads.is_seen(name, function.body.is_some());
                is_seen.then(|| format!("declare function {name}{};", self.signature(function)))
            }
            Decl::Var(variables) => Some(self.variables(variables)),
            Decl::Using(_) => None,
            other => Some(self.of(other.span()).to_owned()),
        }
    }

    fn variables(self, variables: &VarDecl) -> String {
        let kind = if variables.kind == VarDeclKind::Const { "const" } else { "let" };
        let one = |declarator: &rtc_swc::ast::VarDeclarator| match (&declarator.name, declarator.init.as_deref()) {
            (Pat::Ident(name), Some(Expr::Class(class))) if name.type_ann.is_none() => {
                format!("{}: {}", name.id.sym, self.functions(&class.class))
            }
            (Pat::Ident(name), init) => {
                format!("{}{}", name.id.sym, self.type_or_literal(name.type_ann.as_deref(), init))
            }
            (other, _) => self.of(other.span()).to_owned(),
        };
        let all: Vec<String> = variables.decls.iter().map(one).collect();
        format!("declare {kind} {};", all.join(", "))
    }

    /// The type that is written, or the one that the text of the first value says.
    fn type_or_kind(self, written: Option<&TsTypeAnn>, value: Option<&Expr>) -> String {
        match (written, value.and_then(|value| self.kind(value))) {
            (None, Some(kind)) => format!(": {kind}"),
            (written, _) => self.annotation(written),
        }
    }

    /// The type of `value`, when its text says it.
    fn kind(self, value: &Expr) -> Option<String> {
        match value {
            Expr::Lit(Lit::Str(_)) | Expr::Tpl(_) => Some("string".to_owned()),
            Expr::Lit(Lit::Num(_)) => Some("number".to_owned()),
            Expr::Lit(Lit::Bool(_)) => Some("boolean".to_owned()),
            Expr::Lit(Lit::BigInt(_)) => Some("bigint".to_owned()),
            Expr::Unary(minus) if minus.op == UnaryOp::Minus => self.kind(&minus.arg),
            Expr::TsAs(cast) => Some(self.of(cast.type_ann.span()).to_owned()),
            Expr::New(made) if matches!(*made.callee, Expr::Ident(_)) => {
                let types = made.type_args.as_ref().map_or("", |types| self.of(types.span));
                Some(format!("{}{types}", self.of(made.callee.span())))
            }
            Expr::Arrow(arrow) => self.arrow(arrow),
            Expr::Object(object) => {
                let props: Option<Vec<String>> = object.props.iter().map(|prop| self.property(prop)).collect();
                Some(format!("{{ {} }}", props?.join("; ")))
            }
            _ => None,
        }
    }

    fn arrow(self, arrow: &ArrowExpr) -> Option<String> {
        let types = arrow.type_params.as_ref().map_or("", |types| self.of(types.span));
        let given = self.of(arrow.return_type.as_ref()?.type_ann.span());
        let params = arrow.params.iter().enumerate().map(|(place, param)| self.parameter(place, param));
        Some(format!("{types}({}) => {given}", params.collect::<Vec<_>>().join(", ")))
    }

    fn property(self, prop: &PropOrSpread) -> Option<String> {
        let PropOrSpread::Prop(prop) = prop else { return None };
        match prop.as_ref() {
            Prop::Shorthand(name) => Some(format!("{0}: typeof {0}", name.sym)),
            Prop::KeyValue(pair) => Some(format!("{}: {}", self.key(&pair.key), self.kind(&pair.value)?)),
            _ => None,
        }
    }

    /// The type that is written, or the literal that says it.
    fn type_or_literal(self, written: Option<&TsTypeAnn>, value: Option<&Expr>) -> String {
        match (written, value) {
            (None, Some(Expr::Lit(literal @ (Lit::Str(_) | Lit::Num(_) | Lit::Bool(_) | Lit::BigInt(_))))) => {
                format!(" = {}", self.of(literal.span()))
            }
            (written, value) => self.type_or_kind(written, value),
        }
    }

    fn annotation(self, written: Option<&TsTypeAnn>) -> String {
        written.map_or_else(String::new, |written| format!(": {}", self.of(written.type_ann.span())))
    }

    fn signature(self, function: &Function) -> String {
        let types = function.type_params.as_ref().map_or("", |types| self.of(types.span));
        let this = function.this_param.iter().map(|this| self.of(this.span).to_owned());
        let params = function.params.iter().enumerate().map(|(place, param)| self.parameter(place, &param.pat));
        let params: Vec<String> = this.chain(params).collect();
        format!("{types}({}){}", params.join(", "), self.annotation(function.return_type.as_deref()))
    }

    /// The parameter at `place`: one with a value of its own may be left out, and one without a name has its place.
    fn parameter(self, place: usize, pattern: &Pat) -> String {
        match pattern {
            Pat::Ident(name) => {
                format!("{}{}{}", name.id.sym, word(name.id.optional, "?"), self.annotation(name.type_ann.as_deref()))
            }
            Pat::Rest(rest) => {
                let name = match rest.arg.as_ref() {
                    Pat::Ident(name) => name.id.sym.to_string(),
                    _ => format!("arg{place}"),
                };
                format!("...{name}{}", self.annotation(rest.type_ann.as_deref()))
            }
            Pat::Assign(assign) => {
                let (name, written) = match assign.left.as_ref() {
                    Pat::Ident(name) => (name.id.sym.to_string(), name.type_ann.as_deref()),
                    Pat::Object(object) => (format!("arg{place}"), object.type_ann.as_deref()),
                    Pat::Array(array) => (format!("arg{place}"), array.type_ann.as_deref()),
                    _ => (format!("arg{place}"), None),
                };
                format!("{name}?{}", self.type_or_kind(written, Some(&assign.right)))
            }
            Pat::Object(object) => format!("arg{place}{}", self.annotation(object.type_ann.as_deref())),
            Pat::Array(array) => format!("arg{place}{}", self.annotation(array.type_ann.as_deref())),
            Pat::Expr(_) | Pat::Invalid(_) => format!("arg{place}"),
        }
    }

    /// The class `name` from its name on.
    fn class(self, name: &str, class: &Class) -> String {
        let types = class.type_params.as_ref().map_or("", |types| self.of(types.span));
        let given = class.super_type_params.as_ref().map_or("", |types| self.of(types.span));
        let base = class.super_class.as_ref();
        let base = base.map_or_else(String::new, |base| format!(" extends {}{given}", self.of(base.span())));
        let kinds: Vec<&str> = class.implements.iter().map(|kind| self.of(kind.span)).collect();
        let kinds = if kinds.is_empty() { String::new() } else { format!(" implements {}", kinds.join(", ")) };
        let (mut overloads, mut hidden) = (Overloads::default(), BTreeSet::new());
        let members = self.members(class, |member| self.member(member, &mut overloads, &mut hidden));
        format!("{name}{types}{base}{kinds} {members}")
    }

    /// The type of a class that nobody makes objects of: its functions.
    fn functions(self, class: &Class) -> String {
        self.members(class, |member| match member {
            ClassMember::Method(method) if method.is_static && method.accessibility.is_none() => {
                Some(format!("{}{};", self.of(method.key.span()), self.signature(&method.function)))
            }
            _ => None,
        })
    }

    /// The members that `write` gives, in their braces.
    fn members(self, class: &Class, write: impl FnMut(&ClassMember) -> Option<String>) -> String {
        let ends = [
            class.type_params.as_ref().map(|types| types.span.hi),
            class.super_class.as_ref().map(|base| base.span().hi),
            class.super_type_params.as_ref().map(|types| types.span.hi),
            class.implements.last().map(|kind| kind.span.hi),
        ];
        let head = ends.into_iter().flatten().max().unwrap_or(class.span.lo);
        let end = place(class.span.hi);
        let open = self.0[place(head)..end].find('{').map_or(end, |at| place(head) + at);
        self.pieces((open, end), &class.body, Spanned::span, write)
    }

    fn member(self, member: &ClassMember, overloads: &mut Overloads, hidden: &mut BTreeSet<String>) -> Option<String> {
        let mut once = |text: String| hidden.insert(text.clone()).then_some(text);
        match member {
            ClassMember::Constructor(constructor) => {
                let is_seen = overloads.is_seen("constructor", constructor.body.is_some());
                is_seen.then(|| self.constructor(constructor))
            }
            ClassMember::Method(method) => {
                let is_static = word(method.is_static, "static ");
                let name = self.of(method.key.span());
                if method.accessibility == Some(Accessibility::Private) {
                    return once(format!("private {is_static}{name};"));
                }
                let kind = match method.kind {
                    MethodKind::Method => "",
                    MethodKind::Getter => "get ",
                    MethodKind::Setter => "set ",
                };
                let called = format!("{is_static}{kind}{name}");
                let is_seen = overloads.is_seen(&called, method.function.body.is_some());
                let access = keyword(method.accessibility);
                let is_abstract = word(method.is_abstract, "abstract ");
                let optional = word(method.is_optional, "?");
                let signature = self.signature(&method.function);
                is_seen.then(|| format!("{access}{is_abstract}{called}{optional}{signature};"))
            }
            ClassMember::ClassProp(prop) => {
                let is_static = word(prop.is_static, "static ");
                let head = format!("{is_static}{}{}", word(prop.readonly, "readonly "), self.key(&prop.key));
                if prop.accessibility == Some(Accessibility::Private) {
                    return Some(format!("private {head};"));
                }
                let (written, value) = (prop.type_ann.as_deref(), prop.value.as_deref());
                let written = if prop.readonly {
                    self.type_or_literal(written, value)
                } else {
                    self.type_or_kind(written, value)
                };
                let is_abstract = word(prop.is_abstract, "abstract ");
                let optional = word(prop.is_optional, "?");
                Some(format!("{}{is_abstract}{head}{optional}{written};", keyword(prop.accessibility)))
            }
            ClassMember::PrivateMethod(_) | ClassMember::PrivateProp(_) => once(HIDDEN.to_owned()),
            ClassMember::TsIndexSignature(signature) => Some(self.of(signature.span).to_owned()),
            ClassMember::AutoAccessor(_) | ClassMember::Empty(_) | ClassMember::StaticBlock(_) => None,
        }
    }

    fn key(self, key: &PropName) -> &'a str {
        self.of(key.span())
    }

    /// A constructor, with the fields that its parameters declare after it.
    fn constructor(self, constructor: &Constructor) -> String {
        let mut fields = String::new();
        let mut params = Vec::new();
        for (place, param) in constructor.params.iter().enumerate() {
            params.push(match param {
                ParamOrTsParamProp::Param(param) => self.parameter(place, &param.pat),
                ParamOrTsParamProp::TsParamProp(prop) => {
                    fields.push_str("\n  ");
                    fields.push_str(&self.field(prop));
                    match &prop.param {
                        TsParamPropParam::Ident(name) => self.parameter(place, &Pat::Ident(name.clone())),
                        TsParamPropParam::Assign(assign) => self.parameter(place, &Pat::Assign(assign.clone())),
                    }
                }
            });
        }
        format!("{}constructor({});{fields}", keyword(constructor.accessibility), params.join(", "))
    }

    fn field(self, prop: &TsParamProp) -> String {
        let (name, written) = match &prop.param {
            TsParamPropParam::Ident(name) => (name.id.sym.to_string(), name.type_ann.as_deref()),
            TsParamPropParam::Assign(assign) => match assign.left.as_ref() {
                Pat::Ident(name) => (name.id.sym.to_string(), name.type_ann.as_deref()),
                other => (self.of(other.span()).to_owned(), None),
            },
        };
        let is_private = prop.accessibility == Some(Accessibility::Private);
        let written = if is_private { String::new() } else { self.annotation(written) };
        format!("{}{}{name}{written};", keyword(prop.accessibility), word(prop.readonly, "readonly "))
    }
}

#[cfg(test)]
mod tests {
    use rtc_syntax::parse::FileKind;

    use super::declarations;

    fn assert_gives(text: &str, expected: &str) {
        let given = declarations(text, FileKind::Ts).expect("a module");
        assert_eq!(given, format!("{expected}\n\nexport {{}};\n"));
    }

    #[test]
    fn a_function_has_its_signature_with_its_comment() {
        assert_gives(
            "/** Adds. */\nexport function add<T>(a: T, b: i32 = 1, ...rest: T[]): T {\n  return a;\n}\n",
            "/** Adds. */\nexport declare function add<T>(a: T, b?: i32, ...rest: T[]): T;",
        );
        assert_gives(
            "export async function f({ a }: P, [b]: Q = [], c?: R): Promise<void> {}",
            "export declare function f(arg0: P, arg1?: Q, c?: R): Promise<void>;",
        );
    }

    #[test]
    fn what_a_module_keeps_goes_with_its_comment() {
        assert_gives(
            "type A = string;\n/** Hidden. */\nfunction help(): A {\n  return \"\";\n}\nconst x = 1;\nexport type B = A;",
            "type A = string;\nexport type B = A;",
        );
    }

    #[test]
    fn only_the_overloads_of_a_function_are_seen() {
        assert_gives(
            "export function f(a: string): string;\nexport function f(a: i32): i32;\nexport function f(a: unknown): unknown {\n  return a;\n}",
            "export declare function f(a: string): string;\nexport declare function f(a: i32): i32;",
        );
    }

    #[test]
    fn a_function_has_the_members_that_it_is_given() {
        assert_gives(
            "const MIN: i32 = 1;\nconst most = 9;\nfunction help(a: A): B {}\nexport function f(): void {}\nf.MIN = MIN;\nf.least = -9n;\nf.most = most;\nf.help = help;\nf.in = <T>(a: T, b = 1): T => a;\nother.x = 1;\nexport const C = 1;",
            "export declare function f(): void;\nexport declare namespace f {\n  export let MIN: i32;\n  export let least: bigint;\n  export let most: number;\n  export let help: { (a: A): B };\n  let in_: <T>(a: T, b?: number) => T;\n  export { in_ as in };\n}\nexport declare const C = 1;",
        );
        // Those of a function that the module keeps go with it.
        assert_gives("function own(): void {}\nown.a = 1;\nexport const A = 1;", "export declare const A = 1;");
        assert_gives(
            "function own(): void {}\nown.a = 1;\nexport { own as other };",
            "declare function own(): void;\ndeclare namespace own {\n  export let a: number;\n}\nexport { own as other };",
        );
    }

    #[test]
    fn a_path_loses_its_extension() {
        assert_gives(
            "import type { A } from \"./a.ts\";\nexport { b, type C } from \"./b.ts\";\nexport * from \"rt:num\";\nexport { A };",
            "import type { A } from \"./a\";\nexport { b, type C } from \"./b\";\nexport * from \"rt:num\";\nexport { A };",
        );
    }

    #[test]
    fn a_constant_has_its_type_or_its_literal() {
        assert_gives(
            "export const A: readonly i32[] = [1];\nexport const B = \"b\";\nexport let c: i32 = 0;",
            "export declare const A: readonly i32[];\nexport declare const B = \"b\";\nexport declare let c: i32;",
        );
        assert_gives(
            "export const All = class {\n  /** One. */\n  static async one<T>(v: T): Promise<T> {\n    return v;\n  }\n\n  static #two = 2;\n};",
            "export declare const All: {\n  /** One. */\n  one<T>(v: T): Promise<T>;\n};",
        );
    }

    #[test]
    fn a_class_shows_what_its_callers_use() {
        assert_gives(
            "export abstract class A<T> extends B<T> implements C, D {\n  readonly ok = true;\n  count: i32 = 0;\n  private items: T[] = [];\n  #x = 1;\n  #y(): void {}\n  static {\n    start();\n  }\n\n  /** Makes one. */\n  constructor(readonly name: string, other: T, private readonly size: i32 = 1) {\n    super();\n  }\n\n  get length(): i32 {\n    return 0;\n  }\n\n  private get p(): i32 {\n    return 0;\n  }\n\n  private set p(v: i32) {}\n\n  protected static async load(): Promise<void> {}\n\n  abstract next(): T;\n\n  [Symbol.iterator](): Iterator<T> {\n    return this;\n  }\n}",
            "export declare abstract class A<T> extends B<T> implements C, D {\n  readonly ok = true;\n  count: i32;\n  private items;\n  #private;\n\n  /** Makes one. */\n  constructor(name: string, other: T, size?: i32);\n  readonly name: string;\n  private readonly size;\n\n  get length(): i32;\n\n  private p;\n\n  protected static load(): Promise<void>;\n\n  abstract next(): T;\n\n  [Symbol.iterator](): Iterator<T>;\n}",
        );
    }

    #[test]
    fn a_literal_gives_its_type_to_what_starts_with_it() {
        assert_gives(
            "export function f(a = 1, b = true, c = \"c\", d = 1n, e: i32 = 2): void {}",
            "export declare function f(a?: number, b?: boolean, c?: string, d?: bigint, e?: i32): void;",
        );
        assert_gives(
            "export class A {\n  state = 0;\n  static open = false;\n  readonly one = 1;\n}",
            "export declare class A {\n  state: number;\n  static open: boolean;\n  readonly one = 1;\n}",
        );
    }

    #[test]
    fn the_text_of_a_value_gives_its_type() {
        assert_gives(
            "export const all = new Set<string>();\nexport const plain = new Headers();",
            "export declare const all: Set<string>;\nexport declare const plain: Headers;",
        );
        assert_gives(
            "export const paint = {\n  how: \"a\" as Kind,\n  isOn: false,\n  red: (text: string, n = 1): string => text,\n};",
            "export declare const paint: { how: Kind; isOn: boolean; red: (text: string, n?: number) => string };",
        );
        assert_gives(
            "export class A<T> {\n  readonly held = new Map<string, T>();\n  left = new Writer();\n}",
            "export declare class A<T> {\n  readonly held: Map<string, T>;\n  left: Writer;\n}",
        );
    }

    #[test]
    fn a_function_with_another_name_is_of_the_callers_too() {
        assert_gives(
            "function made(a: i32): i32 {\n  return a;\n}\nexport { made as new };",
            "declare function made(a: i32): i32;\nexport { made as new };",
        );
        assert_gives(
            "function count(): void {}\nexport const all = { count };",
            "declare function count(): void;\nexport declare const all: { count: typeof count };",
        );
    }

    #[test]
    fn a_file_with_elements_has_its_declarations() {
        let text = "import { a } from \"./a.tsx\";\nexport function One(): JSX.Element {\n  return <a.b />;\n}";
        let expected = "import { a } from \"./a\";\nexport declare function One(): JSX.Element;\n\nexport {};\n";
        assert_eq!(declarations(text, FileKind::Tsx).as_deref(), Some(expected));
    }

    #[test]
    fn a_text_that_does_not_parse_has_none() {
        assert_eq!(declarations("export function (", FileKind::Ts), None);
    }
}
