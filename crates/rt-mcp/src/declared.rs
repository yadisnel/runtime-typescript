//! What a module exports, as it is written: each declaration without its body.

use std::collections::HashMap;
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

use crate::docs::documented;

/// A name that a module exports.
pub(crate) struct Declared {
    /// Its name; that of a member of the library has its object, as `Array.prototype.at`.
    pub name: String,
    /// Its declaration.
    pub signature: String,
    /// Its documentation.
    pub doc: String,
    /// The example of the documentation.
    pub example: Option<String>,
    /// The declaration, when it leaves out a type that the checker knows.
    pub untyped: Option<Declaration>,
}

impl Declared {
    /// A symbol without documentation.
    pub(crate) fn plain(name: String, signature: String) -> Self {
        Self { name, signature, doc: String::new(), example: None, untyped: None }
    }
}

/// The declarations of a module that something can import, in the order of the text.
pub(crate) fn module(text: &str, module: &Module) -> Vec<Declared> {
    let mut out = Vec::new();
    for item in statements(module) {
        let (doc, example) = documented(text, item.start);
        for Written { name, signature, untyped } in written(text, item.decl) {
            let Some(name) = item.outside(&name) else { continue };
            out.push(Declared { name, signature, doc: doc.clone(), example: example.clone(), untyped });
        }
    }
    out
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
    signature: String,
    untyped: Option<Declaration>,
}

/// The text of some nodes, in one line.
pub(crate) fn line(text: &str, bytes: Range<usize>) -> String {
    let text = text.get(bytes).unwrap_or_default();
    text.trim().trim_end_matches(';').split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of a declaration as it is, without what says how it is exported.
pub(crate) fn whole(text: &str, decl: &Decl) -> String {
    let text = text.get(bytes_of(decl)).unwrap_or_default().trim_end_matches(';');
    text.strip_prefix("declare ").unwrap_or(text).to_owned()
}

fn written(text: &str, decl: &Decl) -> Vec<Written> {
    let place = Place::of(0, decl);
    let one = |name: &str, signature, untyped| vec![Written { name: name.to_owned(), signature, untyped }];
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
            one(name, of_function(text, function), untyped)
        }
        Decl::Class(class) => one(&class.ident.sym, of_class(text, class), None),
        Decl::TsInterface(interface) => one(&interface.id.sym, whole(text, decl), None),
        Decl::TsTypeAlias(alias) => one(&alias.id.sym, whole(text, decl), None),
        Decl::TsEnum(e) => one(&e.id.sym, whole(text, decl), None),
        Decl::Var(var) => var.decls.iter().filter_map(|declarator| of_variable(text, var, declarator)).collect(),
        Decl::Using(_) | Decl::TsModule(_) => Vec::new(),
    }
}

/// Where what a function declares ends: before its body.
fn head_end(function: &Function, end: usize) -> usize {
    let body = function.body.as_ref().map_or(end, |body| bytes_of(body).start);
    function.return_type.as_ref().map_or(body, |ty| bytes_of(ty.as_ref()).end)
}

fn of_function(text: &str, function: &FnDecl) -> String {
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
    Some(Written { name, signature: format!("{word} {}", line(text, bytes.start..end)), untyped })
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
    let head = line(text, start..ends.into_iter().flatten().max().unwrap_or(start));
    let members: Vec<String> =
        class.body.iter().filter_map(|member| of_member(text, member)).map(|member| format!("  {member};\n")).collect();
    format!("{head} {{\n{}}}", members.concat())
}

fn of_member(text: &str, member: &ClassMember) -> Option<String> {
    let is_hidden = |access: Option<Accessibility>| access == Some(Accessibility::Private);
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
