//! What a module exports, as it is written: each declaration without its body.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use rt_lint::names::export_name;
use rt_lsp::handlers::bytes_of;
use rt_lsp::names::Place;
use rt_lsp::outline::{Declaration, What};
use rtc_swc::ast::{
    Accessibility, Class, ClassDecl, ClassMember, Decl, ExportSpecifier, Expr, FnDecl, Function, Module, ModuleDecl,
    ModuleItem, Pat, Stmt, VarDecl, VarDeclKind, VarDeclarator,
};
use rtc_syntax::docs::documentation;

use crate::{assigned, members};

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
        for Written { name, what, signature, untyped, mut members } in written(text, item.decl) {
            members.extend(assigned::inside(text, module, item.decl));
            members.extend(assigned::to(text, module, &name));
            let Some(name) = item.outside(&name).or_else(|| every.then_some(name)) else { continue };
            let (doc, example, start) = (doc.clone(), example.clone(), item.start);
            let parents = if every { Vec::new() } else { inherit(text, &all, item.decl, &mut members) };
            out.push(Declared { name, what, signature, doc, example, untyped, members, parents, start });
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
        let is_hidden = |one: &&Statement<'_>| own_name(one.decl) == Some(name) && one.outside(name).is_none();
        let Some(parent) = all.iter().find(is_hidden).filter(|_| seen.insert(name)) else {
            others.push(name.to_owned());
            continue;
        };
        let of_parent = members::of(text, parent.decl).into_iter().filter(|one| !(is_value && one.is_constructor()));
        members.extend(of_parent.filter(|member| known.insert(member.name.clone())));
        parents.extend(members::parents(parent.decl));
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

/// A statement that declares something.
struct Statement<'a> {
    /// Where it starts, after its documentation.
    start: u32,
    decl: &'a Decl,
    /// The names that `export { … }` gives to those of the module; none when the statement itself exports.
    renamed: Option<Rc<HashMap<String, String>>>,
}

impl Statement<'_> {
    /// The name that something it declares has for an import; none when nothing can import it.
    fn outside(&self, own: &str) -> Option<String> {
        self.renamed.as_ref().map_or_else(|| Some(own.to_owned()), |names| names.get(own).cloned())
    }
}

fn statements(module: &Module) -> Vec<Statement<'_>> {
    let named = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) if export.src.is_none() => Some(&export.specifiers),
        _ => None,
    });
    let renamed = named.flatten().filter_map(|specifier| match specifier {
        ExportSpecifier::Named(named) => {
            let outside = named.exported.as_ref().unwrap_or(&named.orig);
            Some((export_name(&named.orig).to_owned(), export_name(outside).to_owned()))
        }
        _ => None,
    });
    let renamed: Rc<HashMap<String, String>> = Rc::new(renamed.collect());
    let declares = |item| match item {
        &ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(ref export)) => Some((&export.decl, None)),
        ModuleItem::Stmt(Stmt::Decl(decl)) => Some((decl, Some(Rc::clone(&renamed)))),
        _ => None,
    };
    let one = |item| declares(item).map(|(decl, renamed)| Statement { start: Place::of(0, item).start, decl, renamed });
    module.body.iter().filter_map(one).collect()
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
            let untyped = function.function.return_type.is_none().then(|| Declaration {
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
        Decl::Var(var) => var.decls.iter().filter_map(|declarator| of_variable(text, var, declarator)).collect(),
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

/// A variable with the type it is given, or with its value when it has none.
fn of_variable(text: &str, var: &VarDecl, declarator: &VarDeclarator) -> Option<Written> {
    let Pat::Ident(ident) = &declarator.name else { return None };
    let (what, word) = match var.kind {
        VarDeclKind::Const => (What::Const, "const"),
        VarDeclKind::Let => (What::Let, "let"),
        VarDeclKind::Var => (What::Var, "var"),
    };
    let bytes = bytes_of(declarator);
    if let (None, Some(Expr::Class(value))) = (&ident.type_ann, declarator.init.as_deref()) {
        let name = ident.id.sym.to_string();
        let signature = format!("{word} {name} = {}", of_body(text, "class", &value.class));
        return Some(Written { name, what, signature, untyped: None, members: members::of_class(text, &value.class) });
    }
    let end = match (&ident.type_ann, declarator.init.as_deref()) {
        (Some(ty), _) => bytes_of(ty.as_ref()).end,
        (None, Some(Expr::Arrow(arrow))) => bytes_of(arrow.body.as_ref()).start,
        _ => bytes.end,
    };
    let name = ident.id.sym.to_string();
    let untyped = ident.type_ann.is_none().then(|| Declaration {
        what,
        name: name.clone(),
        place: Place::of(0, &ident.id),
        whole: Place::of(0, declarator),
        depth: 0,
    });
    let signature = format!("{word} {}", line(text, bytes.start..end));
    Some(Written { name, what, signature, untyped, members: Vec::new() })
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
