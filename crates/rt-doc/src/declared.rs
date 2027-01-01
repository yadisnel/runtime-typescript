//! What a module exports, as it is written: each declaration without its body.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use rt_lint::names::export_name;
use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::{Declaration, What};
use rtc_swc::ast::{
    Accessibility, Class, ClassDecl, ClassMember, Decl, DefaultDecl, ExportSpecifier, Expr, FnDecl, Function, Ident,
    Module, ModuleDecl, ModuleItem, ObjectPatProp, Pat, Stmt, VarDecl, VarDeclKind, VarDeclarator,
};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::docs::documentation;

use crate::{assigned, members};

/// The name of what a module exports by default.
const DEFAULT: &str = "default";

/// A name that a module exports, or a member of one.
#[derive(Clone, Debug)]
pub struct Declared {
    /// Its name; that of a member of the library has its object, as `Array.prototype.at`.
    pub name: String,
    /// What it is.
    pub what: What,
    /// Its declaration.
    pub signature: String,
    /// Its documentation.
    pub doc: String,
    /// The example of the documentation.
    pub example: Option<String>,
    /// The declaration, when it leaves out a type that the checker knows.
    pub untyped: Option<Declaration>,
    /// What can be used of a class or of an interface from outside.
    pub members: Vec<Self>,
    /// What it extends that is not in its own file, or that something can import.
    pub parents: Vec<String>,
    /// The byte where its statement starts, after the documentation.
    pub start: u32,
}

impl Declared {
    /// Whether it makes a class, which a value of that class cannot do.
    pub(crate) fn is_constructor(&self) -> bool {
        matches!(self.what, What::Constructor)
    }

    /// A symbol without documentation.
    #[must_use]
    pub const fn plain(name: String, what: What, signature: String) -> Self {
        Self {
            name,
            what,
            signature,
            doc: String::new(),
            example: None,
            untyped: None,
            members: Vec::new(),
            parents: Vec::new(),
            start: 0,
        }
    }
}

/// The declarations of a module that something can import, in the order of the text.
#[must_use]
pub fn module(text: &str, module: &Module) -> Vec<Declared> {
    declarations(text, module, false)
}

/// The declarations of a module: those that something can import, or all of them by their own names when `every`.
#[must_use]
pub fn declarations(text: &str, module: &Module, every: bool) -> Vec<Declared> {
    let mut out = Vec::new();
    let all = statements(module);
    for item in &all {
        let (doc, example) = documented(text, item.start);
        for Written { name, what, signature, untyped, mut members } in written(text, &item.decl) {
            members.extend(assigned::inside(text, module, &item.decl));
            members.extend(assigned::to(text, module, &name));
            let mut names = item.outside(&name);
            if names.is_empty() && every {
                names.push(name);
            }
            if names.is_empty() {
                continue;
            }
            let parents = if every { Vec::new() } else { inherit(text, &all, &item.decl, &mut members) };
            let (doc, example, start) = (doc.clone(), example.clone(), item.start);
            let one = Declared { name: String::new(), what, signature, doc, example, untyped, members, parents, start };
            out.extend(names.into_iter().map(|name| Declared { name, ..one.clone() }));
        }
    }
    out
}

/// Adds to the members of a declaration those that it has from what nothing can import, which has no entry of its own.
/// Gives the names of the others that it extends.
fn inherit(text: &str, all: &[Statement<'_>], decl: &Decl, members: &mut Vec<Declared>) -> Vec<String> {
    let mut known: HashSet<String> = members.iter().map(|member| member.name.clone()).collect();
    let mut seen = HashSet::new();
    let is_value = matches!(decl, Decl::Var(_));
    let (mut parents, mut others) = (members::parents(decl), Vec::new());
    while let Some(name) = parents.pop() {
        let is_hidden = |one: &&Statement<'_>| own_name(&one.decl) == Some(name) && one.outside(name).is_empty();
        let Some(parent) = all.iter().find(is_hidden).filter(|_| seen.insert(name)) else {
            others.push(name.to_owned());
            continue;
        };
        let of_parent = members::of(text, &parent.decl).into_iter().filter(|one| !(is_value && one.is_constructor()));
        members.extend(of_parent.filter(|member| known.insert(member.name.clone())));
        parents.extend(members::parents(&parent.decl));
    }
    others
}

/// The name of a class or of an interface.
fn own_name(decl: &Decl) -> Option<&str> {
    match decl {
        Decl::Class(class) => Some(&class.ident.sym),
        Decl::TsInterface(interface) => Some(&interface.id.sym),
        _ => None,
    }
}

/// The documentation before a byte, and the example inside it.
#[must_use]
pub fn documented(text: &str, start: u32) -> (String, Option<String>) {
    const EXAMPLE: &str = "@example";
    let said = documentation(text, start).unwrap_or_default();
    let Some((before, rest)) = said.split_once(EXAMPLE) else { return (said, None) };
    let ends = rest.match_indices("\n@").next().map_or(rest.len(), |(at, _)| at);
    let (example, after) = rest.split_at(ends);
    let doc = format!("{}{after}", before.trim_end());
    (doc.trim().to_owned(), Some(example.trim().to_owned()).filter(|example| !example.is_empty()))
}

/// How a statement exports what it declares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Exports {
    Nothing,
    ByName,
    ByDefault,
}

/// A statement that declares something.
struct Statement<'a> {
    /// Where it starts, after its documentation.
    start: u32,
    decl: Cow<'a, Decl>,
    exports: Exports,
    /// The names that `export { … }` and `export default …` give to those of the module.
    renamed: Rc<HashMap<String, Vec<String>>>,
}

impl Statement<'_> {
    /// The names that something it declares has for an import; none when nothing can import it.
    fn outside(&self, own: &str) -> Vec<String> {
        let first = match self.exports {
            Exports::Nothing => None,
            Exports::ByName => Some(own),
            Exports::ByDefault => Some(DEFAULT),
        };
        first.map(str::to_owned).into_iter().chain(self.renamed.get(own).into_iter().flatten().cloned()).collect()
    }
}

/// The names that the statements of a module give to what others of it declare.
fn renamed(module: &Module) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut add = |own: &str, outside: &str| out.entry(own.to_owned()).or_default().push(outside.to_owned());
    for item in &module.body {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) if export.src.is_none() => {
                for specifier in &export.specifiers {
                    if let ExportSpecifier::Named(named) = specifier {
                        add(export_name(&named.orig), export_name(named.exported.as_ref().unwrap_or(&named.orig)));
                    }
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                if let Expr::Ident(ident) = export.expr.as_ref() {
                    add(&ident.sym, DEFAULT);
                }
            }
            _ => {}
        }
    }
    out
}

/// What `export default` exports, as the declaration that it would be by itself.
fn by_default(item: &ModuleItem) -> Option<Decl> {
    // The name of what has none is at its first word, `class` in a class.
    let named = |own: Option<&Ident>, whole: Span| {
        let span = Span { lo: whole.lo, hi: BytePos(whole.lo.0 + 5) };
        own.cloned().unwrap_or_else(|| Ident { span, sym: DEFAULT.into(), ..Ident::default() })
    };
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => Some(match &export.decl {
            DefaultDecl::Fn(one) => {
                let ident = named(one.ident.as_ref(), one.span());
                Decl::Fn(FnDecl { ident, declare: false, function: one.function.clone() })
            }
            DefaultDecl::Class(one) => {
                let ident = named(one.ident.as_ref(), one.span());
                Decl::Class(ClassDecl { ident, declare: false, class: one.class.clone() })
            }
            DefaultDecl::TsInterfaceDecl(one) => Decl::TsInterface(one.clone()),
        }),
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) if !matches!(*export.expr, Expr::Ident(_)) => {
            let span = export.expr.span();
            let name = Pat::Ident(named(None, span).into());
            let value = VarDeclarator { span, name, init: Some(export.expr.clone()), definite: false };
            Some(Decl::Var(Box::new(VarDecl { kind: VarDeclKind::Const, decls: vec![value], ..VarDecl::default() })))
        }
        _ => None,
    }
}

fn statement<'a>(item: &'a ModuleItem, renamed: &Rc<HashMap<String, Vec<String>>>) -> Option<Statement<'a>> {
    let (decl, exports) = match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => (Cow::Borrowed(&export.decl), Exports::ByName),
        ModuleItem::Stmt(Stmt::Decl(decl)) => (Cow::Borrowed(decl), Exports::Nothing),
        _ => (Cow::Owned(by_default(item)?), Exports::ByDefault),
    };
    Some(Statement { start: Place::of(0, item).start, decl, exports, renamed: Rc::clone(renamed) })
}

fn statements(module: &Module) -> Vec<Statement<'_>> {
    let renamed = Rc::new(renamed(module));
    module.body.iter().filter_map(|item| statement(item, &renamed)).collect()
}

/// Something that a statement declares, by its own name.
struct Written {
    name: String,
    what: What,
    signature: String,
    untyped: Option<Declaration>,
    members: Vec<Declared>,
}

/// The text of some nodes, in one line. What is broken inside its brackets has no space next to them.
#[must_use]
pub fn line(text: &str, bytes: Range<usize>) -> String {
    let text = text.get(bytes).unwrap_or_default().trim().trim_end_matches(';');
    let mut out = String::new();
    for part in text.lines().map(str::trim).filter(|part| !part.is_empty()) {
        if part.starts_with(['>', ')', ']']) {
            out.truncate(out.trim_end_matches(',').len());
        } else if !out.is_empty() && !out.ends_with(['<', '(', '[']) {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// The text of a declaration as it is, without what says how it is exported.
#[must_use]
pub fn whole(text: &str, decl: &Decl) -> String {
    let text = text.get(bytes_of(decl)).unwrap_or_default().trim_end_matches(';');
    text.strip_prefix("declare ").unwrap_or(text).to_owned()
}

fn written(text: &str, decl: &Decl) -> Vec<Written> {
    let place = Place::of(0, decl);
    let one = |name: &str, what, signature, untyped, members| {
        vec![Written { name: name.to_owned(), what, signature, untyped, members }]
    };
    match decl {
        Decl::Fn(function) => {
            let name = &*function.ident.sym;
            let untyped = (function.function.return_type.is_none() && name != DEFAULT).then(|| Declaration {
                what: What::Function,
                name: name.to_owned(),
                place: Place::of(0, &function.ident),
                whole: place,
                depth: 0,
            });
            one(name, What::Function, of_function(text, function), untyped, Vec::new())
        }
        Decl::Class(class) => one(&class.ident.sym, What::Class, of_class(text, class), None, members::of(text, decl)),
        Decl::TsInterface(interface) => {
            one(&interface.id.sym, What::Interface, whole(text, decl), None, members::of(text, decl))
        }
        Decl::TsTypeAlias(alias) => one(&alias.id.sym, What::Alias, whole(text, decl), None, Vec::new()),
        Decl::TsEnum(e) => one(&e.id.sym, What::Enum, whole(text, decl), None, Vec::new()),
        Decl::Var(var) => var.decls.iter().flat_map(|declarator| of_variable(text, var, declarator)).collect(),
        Decl::Using(_) | Decl::TsModule(_) => Vec::new(),
    }
}

/// Where what a function declares ends: before its body.
pub(crate) fn head_end(function: &Function, end: usize) -> usize {
    let body = function.body.as_ref().map_or(end, |body| bytes_of(body).start);
    function.return_type.as_ref().map_or(body, |ty| bytes_of(ty.as_ref()).end)
}

pub(crate) fn of_function(text: &str, function: &FnDecl) -> String {
    let bytes = bytes_of(function);
    let head = line(text, bytes.start..head_end(&function.function, bytes.end));
    head.strip_prefix("declare ").unwrap_or(&head).to_owned()
}

/// The names that a pattern declares.
fn names_of(pat: &Pat) -> Vec<&Ident> {
    match pat {
        Pat::Ident(ident) => vec![&ident.id],
        Pat::Assign(assign) => names_of(&assign.left),
        Pat::Rest(rest) => names_of(&rest.arg),
        Pat::Array(array) => array.elems.iter().flatten().flat_map(names_of).collect(),
        Pat::Object(object) => {
            let mut names = Vec::new();
            for prop in &object.props {
                match prop {
                    ObjectPatProp::KeyValue(pair) => names.extend(names_of(&pair.value)),
                    ObjectPatProp::Assign(assign) => names.push(&assign.key.id),
                    ObjectPatProp::Rest(rest) => names.extend(names_of(&rest.arg)),
                }
            }
            names
        }
        Pat::Expr(_) | Pat::Invalid(_) => Vec::new(),
    }
}

/// A variable with the type it is given, or with its value when it has none. Those of a pattern have only their names
/// until the checker says their types.
fn of_variable(text: &str, var: &VarDecl, declarator: &VarDeclarator) -> Vec<Written> {
    let (what, word) = match var.kind {
        VarDeclKind::Const => (What::Const, "const"),
        VarDeclKind::Let => (What::Let, "let"),
        VarDeclKind::Var => (What::Var, "var"),
    };
    let untyped = |ident: &Ident| {
        let (place, whole) = (Place::of(0, ident), Place::of(0, declarator));
        Declaration { what, name: ident.sym.to_string(), place, whole, depth: 0 }
    };
    let Pat::Ident(ident) = &declarator.name else {
        let one = |ident: &Ident| {
            let (name, signature) = (ident.sym.to_string(), format!("{word} {}", ident.sym));
            Written { name, what, signature, untyped: Some(untyped(ident)), members: Vec::new() }
        };
        return names_of(&declarator.name).into_iter().map(one).collect();
    };
    let (name, init) = (ident.id.sym.to_string(), declarator.init.as_deref());
    if name == DEFAULT {
        let signature = format!("{word} {name}{}", init.map(|value| of_default(text, value)).unwrap_or_default());
        return vec![Written { name, what, signature, untyped: None, members: Vec::new() }];
    }
    let bytes = bytes_of(declarator);
    if let (None, Some(Expr::Class(value))) = (&ident.type_ann, init) {
        let signature = format!("{word} {name} = {}", of_body(text, "class", &value.class));
        let members = members::of_class(text, &value.class);
        return vec![Written { name, what, signature, untyped: None, members }];
    }
    let end = match (&ident.type_ann, init) {
        (Some(ty), _) => bytes_of(ty.as_ref()).end,
        (None, Some(Expr::Arrow(arrow))) => bytes_of(arrow.body.as_ref()).start,
        _ => bytes.end,
    };
    let untyped = ident.type_ann.is_none().then(|| untyped(&ident.id));
    let signature = format!("{word} {}", line(text, bytes.start..end));
    vec![Written { name, what, signature, untyped, members: Vec::new() }]
}

/// The value that a module exports by default, without the body of a function. What an object has are its members.
fn of_default(text: &str, value: &Expr) -> String {
    let bytes = bytes_of(value);
    match value {
        Expr::Object(_) => String::new(),
        Expr::Arrow(arrow) => {
            let head = line(text, bytes.start..bytes_of(arrow.body.as_ref()).start);
            format!(" = {}", head.trim_end_matches("=>").trim_end())
        }
        _ => format!(" = {}", line(text, bytes)),
    }
}

/// A class with what can be used of it from outside, a member in each line.
fn of_class(text: &str, declared: &ClassDecl) -> String {
    let class: &Class = &declared.class;
    let ends = [
        Some(bytes_of(&declared.ident).end),
        class.type_params.as_ref().map(|all| bytes_of(all.as_ref()).end),
        class.super_class.as_ref().map(|parent| bytes_of(parent.as_ref()).end),
        class.super_type_params.as_ref().map(|all| bytes_of(all.as_ref()).end),
        class.implements.last().map(|last| bytes_of(last).end),
    ];
    let start = bytes_of(declared).start;
    of_body(text, &line(text, start..ends.into_iter().flatten().max().unwrap_or(start)), class)
}

fn of_body(text: &str, head: &str, class: &Class) -> String {
    let members: Vec<String> =
        class.body.iter().filter_map(|member| of_member(text, member)).map(|member| format!("  {member};\n")).collect();
    format!("{head} {{\n{}}}", members.concat())
}

pub(crate) fn is_hidden(access: Option<Accessibility>) -> bool {
    access == Some(Accessibility::Private)
}

pub(crate) fn of_member(text: &str, member: &ClassMember) -> Option<String> {
    let bytes = bytes_of(member);
    let end = match member {
        ClassMember::Constructor(made) if !is_hidden(made.accessibility) => {
            made.body.as_ref().map_or(bytes.end, |body| bytes_of(body).start)
        }
        ClassMember::Method(method) if !is_hidden(method.accessibility) => head_end(&method.function, bytes.end),
        ClassMember::ClassProp(prop) if !is_hidden(prop.accessibility) => {
            prop.type_ann.as_ref().map_or(bytes.end, |ty| bytes_of(ty.as_ref()).end)
        }
        _ => return None,
    };
    Some(line(text, bytes.start..end))
}
