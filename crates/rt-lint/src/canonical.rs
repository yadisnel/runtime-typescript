//! The canonical URL that the metadata of a page or of a layout give, when the module says it.

use rtc_diag::Span;
use rtc_swc::ast::{
    ArrowFunctionBody, Class, Decl, ExportSpecifier, Expr, Function, ModuleDecl, ModuleItem, Prop, PropOrSpread, Stmt,
};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};

use crate::functions::{Piece, pieces};
use crate::module::{Module, bare, key};
use crate::names::{Kind, export_name};

/// What a module says of the canonical URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Canonical {
    /// Nothing: a page has the one of its layouts.
    Nothing,
    /// One that is known only while the program runs, or in another module.
    Unknown,
    /// The text of one, and where it is.
    Is(String, Span),
}

/// That of `module`. What `generateMetadata` gives takes the place of `metadata`.
pub fn canonical(module: &Module<'_>) -> Canonical {
    match exported(module, "generateMetadata", generated) {
        Canonical::Nothing => exported(module, "metadata", |module, code| match code {
            Piece::Expr(value) => of_metadata(module, value),
            Piece::Function(_) | Piece::Stmt(_) => Canonical::Unknown,
        }),
        said => said,
    }
}

/// What `read` finds in the export `name`.
fn exported<'a>(module: &Module<'a>, name: &str, read: fn(&Module<'a>, Piece<'a>) -> Canonical) -> Canonical {
    let own = pieces(module).into_iter().find(|piece| piece.exported && piece.name == Some(name));
    match own {
        Some(piece) => read(module, piece.code),
        None if module.ast.body.iter().any(|item| gives_from_elsewhere(item, name)) => Canonical::Unknown,
        None => Canonical::Nothing,
    }
}

/// Whether `item` is an `export { … }` or an `export *` that may give `name`.
fn gives_from_elsewhere(item: &ModuleItem, name: &str) -> bool {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportAll(_)) => true,
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => export.specifiers.iter().any(|one| match one {
            ExportSpecifier::Named(one) => export_name(one.exported.as_ref().unwrap_or(&one.orig)) == name,
            ExportSpecifier::Namespace(_) | ExportSpecifier::Default(_) => false,
        }),
        _ => false,
    }
}

/// What a function that gives metadata always says.
fn generated<'a>(module: &Module<'a>, code: Piece<'a>) -> Canonical {
    let mut returns = Returns(Vec::new());
    match code {
        Piece::Function(function) => returns.body(function),
        Piece::Expr(value) => match module.held(value) {
            Expr::Fn(function) => returns.body(&function.function),
            Expr::Arrow(arrow) => match arrow.body.as_ref() {
                ArrowFunctionBody::Expr(value) => returns.0.push(Some(value)),
                ArrowFunctionBody::FunctionBody(body) => returns.statements(&body.stmts),
            },
            _ => return Canonical::Unknown,
        },
        Piece::Stmt(_) => return Canonical::Unknown,
    }
    let mut said =
        returns.0.into_iter().map(|value| value.map_or(Canonical::Unknown, |value| of_metadata(module, value)));
    let Some(first) = said.next() else { return Canonical::Unknown };
    if said.all(|other| is_same(&first, &other)) { first } else { Canonical::Unknown }
}

/// Whether two answers of a function say the same, wherever they are.
fn is_same(one: &Canonical, other: &Canonical) -> bool {
    match (one, other) {
        (Canonical::Is(text, _), Canonical::Is(again, _)) => text == again,
        _ => one == other,
    }
}

/// The values that a function returns, without those of the functions inside it.
struct Returns<'a>(Vec<Option<&'a Expr>>);

impl<'a> Returns<'a> {
    fn body(&mut self, function: &'a Function) {
        if let Some(body) = &function.body {
            self.statements(&body.stmts);
        }
    }
}

impl<'a> Visit<'a> for Returns<'a> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Return(returned) = stmt {
            self.0.push(returned.arg.as_deref());
        } else {
            walk::walk_stmt(self, stmt);
        }
    }

    fn expr(&mut self, _: &'a Expr) {}

    fn decl(&mut self, _: &'a Decl) {}

    fn function(&mut self, _: &'a Function) {}

    fn class(&mut self, _: &'a Class) {}
}

/// What an object of metadata says.
fn of_metadata(module: &Module<'_>, metadata: &Expr) -> Canonical {
    let alternates = match field(module, metadata, "alternates") {
        Ok(Some(alternates)) => alternates,
        Ok(None) => return Canonical::Nothing,
        Err(Unsaid) => return Canonical::Unknown,
    };
    match field(module, alternates, "canonical") {
        Ok(Some(value)) => module
            .constant_text(value)
            .map_or(Canonical::Unknown, |text| Canonical::Is(text, module.place(bare(value).span()))),
        Ok(None) => Canonical::Nothing,
        Err(Unsaid) => Canonical::Unknown,
    }
}

/// The module does not say whether an object has the field, or with what value.
struct Unsaid;

/// The value of the field `name` of an object that the module writes; none when the object has no such field.
fn field<'e, 'a: 'e>(module: &Module<'a>, object: &'e Expr, name: &str) -> Result<Option<&'e Expr>, Unsaid> {
    let Expr::Object(object) = module.held(object) else { return Err(Unsaid) };
    // The last one is the one that counts.
    for prop in object.props.iter().rev() {
        let PropOrSpread::Prop(prop) = prop else { return Err(Unsaid) };
        match prop.as_ref() {
            Prop::KeyValue(pair) => match key(&pair.key) {
                Some(own) if own == name => return Ok(Some(&pair.value)),
                Some(_) => {}
                None => return Err(Unsaid),
            },
            Prop::Shorthand(own) if &*own.sym != name => {}
            Prop::Shorthand(own) => {
                return match module.names.binding(own).map(|binding| binding.kind) {
                    Some(Kind::Variable(Some(value))) => Ok(Some(value)),
                    _ => Err(Unsaid),
                };
            }
            _ => return Err(Unsaid),
        }
    }
    Ok(None)
}
