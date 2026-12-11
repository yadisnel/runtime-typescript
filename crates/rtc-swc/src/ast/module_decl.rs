use crate::atoms::Atom;
use crate::common::{DUMMY_SP, Span, util::take::Take};
use std::borrow::Cow;

use crate::ast::{
    BindingIdent, IdentName, ObjectLit,
    decl::Decl,
    expr::{ClassExpr, Expr, FnExpr},
    ident::Ident,
    lit::Str,
    typescript::{TsExportAssignment, TsImportEqualsDecl, TsInterfaceDecl, TsNamespaceExportDecl},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModuleDecl {
    Import(ImportDecl),

    ExportDecl(ExportDecl),

    ExportNamed(NamedExport),

    ExportDefaultDecl(ExportDefaultDecl),

    ExportDefaultExpr(ExportDefaultExpr),

    ExportAll(ExportAll),

    TsImportEquals(Box<TsImportEqualsDecl>),

    TsExportAssignment(TsExportAssignment),

    TsNamespaceExport(TsNamespaceExportDecl),
}

impl crate::common::Spanned for ModuleDecl {
    fn span(&self) -> crate::common::Span {
        match self {
            ModuleDecl::Import(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::ExportDecl(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::ExportNamed(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::ExportDefaultDecl(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::ExportDefaultExpr(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::ExportAll(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::TsImportEquals(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::TsExportAssignment(f0) => crate::common::Spanned::span(f0),
            ModuleDecl::TsNamespaceExport(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ImportDecl> for ModuleDecl {
    fn from(v: ImportDecl) -> Self {
        ModuleDecl::Import(v)
    }
}

impl From<ExportDecl> for ModuleDecl {
    fn from(v: ExportDecl) -> Self {
        ModuleDecl::ExportDecl(v)
    }
}

impl From<NamedExport> for ModuleDecl {
    fn from(v: NamedExport) -> Self {
        ModuleDecl::ExportNamed(v)
    }
}

impl From<ExportDefaultDecl> for ModuleDecl {
    fn from(v: ExportDefaultDecl) -> Self {
        ModuleDecl::ExportDefaultDecl(v)
    }
}

impl From<ExportDefaultExpr> for ModuleDecl {
    fn from(v: ExportDefaultExpr) -> Self {
        ModuleDecl::ExportDefaultExpr(v)
    }
}

impl From<ExportAll> for ModuleDecl {
    fn from(v: ExportAll) -> Self {
        ModuleDecl::ExportAll(v)
    }
}

impl From<Box<TsImportEqualsDecl>> for ModuleDecl {
    fn from(v: Box<TsImportEqualsDecl>) -> Self {
        ModuleDecl::TsImportEquals(v)
    }
}

impl From<TsExportAssignment> for ModuleDecl {
    fn from(v: TsExportAssignment) -> Self {
        ModuleDecl::TsExportAssignment(v)
    }
}

impl From<TsNamespaceExportDecl> for ModuleDecl {
    fn from(v: TsNamespaceExportDecl) -> Self {
        ModuleDecl::TsNamespaceExport(v)
    }
}

boxed!(ModuleDecl, [TsImportEqualsDecl]);

macro_rules! module_decl {
    ([$($variant:ty),*]) => {
        $(
            bridge_from!(crate::ast::ModuleItem, crate::ast::ModuleDecl, $variant);
        )*
    };
}

module_decl!([
    ImportDecl,
    ExportDecl,
    NamedExport,
    ExportDefaultDecl,
    ExportDefaultExpr,
    ExportAll,
    TsImportEqualsDecl,
    TsExportAssignment,
    TsNamespaceExportDecl
]);

impl Take for ModuleDecl {
    fn dummy() -> Self {
        ImportDecl::dummy().into()
    }
}

/// Default exports other than **direct** function expression or class
/// expression.
///
///
/// # Note
///
/// ```ts
/// export default function Foo() {
/// }
/// ```
///
/// is [`ExportDefaultDecl`] and it's hoisted.
///
/// ```ts
/// export default (function Foo() {
/// })
/// ```
///
/// is [`ExportDefaultExpr`] and it's not hoisted.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDefaultExpr {
    pub span: Span,

    pub expr: Box<Expr>,
}

impl crate::common::Spanned for ExportDefaultExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDecl {
    pub span: Span,

    pub decl: Decl,
}

impl crate::common::Spanned for ExportDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportDecl {
    pub span: Span,

    pub specifiers: Vec<ImportSpecifier>,

    pub src: Box<Str>,

    pub type_only: bool,

    pub with: Option<Box<ObjectLit>>,

    pub phase: ImportPhase,
}

impl crate::common::Spanned for ImportDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum ImportPhase {
    #[default]
    Evaluation,
    Source,
    Defer,
}

impl Take for ImportDecl {
    fn dummy() -> Self {
        ImportDecl {
            span: DUMMY_SP,
            specifiers: Take::dummy(),
            src: Take::dummy(),
            type_only: Default::default(),
            with: Take::dummy(),
            phase: Default::default(),
        }
    }
}

/// `export * from 'mod'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportAll {
    pub span: Span,

    pub src: Box<Str>,

    pub type_only: bool,

    pub with: Option<Box<ObjectLit>>,
}

impl crate::common::Spanned for ExportAll {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ExportAll {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            src: Take::dummy(),
            type_only: Default::default(),
            with: Take::dummy(),
        }
    }
}

/// `export { foo } from 'mod'`
/// `export { foo as bar } from 'mod'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NamedExport {
    pub span: Span,

    pub specifiers: Vec<ExportSpecifier>,

    pub src: Option<Box<Str>>,

    pub type_only: bool,

    pub with: Option<Box<ObjectLit>>,
}

impl crate::common::Spanned for NamedExport {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for NamedExport {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            specifiers: Take::dummy(),
            src: Take::dummy(),
            type_only: Default::default(),
            with: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDefaultDecl {
    pub span: Span,

    pub decl: DefaultDecl,
}

impl crate::common::Spanned for ExportDefaultDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DefaultDecl {
    Class(ClassExpr),

    Fn(FnExpr),

    TsInterfaceDecl(Box<TsInterfaceDecl>),
}

impl crate::common::Spanned for DefaultDecl {
    fn span(&self) -> crate::common::Span {
        match self {
            DefaultDecl::Class(f0) => crate::common::Spanned::span(f0),
            DefaultDecl::Fn(f0) => crate::common::Spanned::span(f0),
            DefaultDecl::TsInterfaceDecl(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ClassExpr> for DefaultDecl {
    fn from(v: ClassExpr) -> Self {
        DefaultDecl::Class(v)
    }
}

impl From<FnExpr> for DefaultDecl {
    fn from(v: FnExpr) -> Self {
        DefaultDecl::Fn(v)
    }
}

impl From<Box<TsInterfaceDecl>> for DefaultDecl {
    fn from(v: Box<TsInterfaceDecl>) -> Self {
        DefaultDecl::TsInterfaceDecl(v)
    }
}

impl DefaultDecl {
    pub fn is_fn_expr(&self) -> bool {
        matches!(self, DefaultDecl::Fn(..))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ImportSpecifier {
    Named(ImportNamedSpecifier),

    Default(ImportDefaultSpecifier),

    Namespace(ImportStarAsSpecifier),
}

impl crate::common::Spanned for ImportSpecifier {
    fn span(&self) -> crate::common::Span {
        match self {
            ImportSpecifier::Named(f0) => crate::common::Spanned::span(f0),
            ImportSpecifier::Default(f0) => crate::common::Spanned::span(f0),
            ImportSpecifier::Namespace(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ImportNamedSpecifier> for ImportSpecifier {
    fn from(v: ImportNamedSpecifier) -> Self {
        ImportSpecifier::Named(v)
    }
}

impl From<ImportDefaultSpecifier> for ImportSpecifier {
    fn from(v: ImportDefaultSpecifier) -> Self {
        ImportSpecifier::Default(v)
    }
}

impl From<ImportStarAsSpecifier> for ImportSpecifier {
    fn from(v: ImportStarAsSpecifier) -> Self {
        ImportSpecifier::Namespace(v)
    }
}

impl ImportSpecifier {
    pub fn is_type_only(&self) -> bool {
        match self {
            ImportSpecifier::Named(named) => named.is_type_only,
            ImportSpecifier::Default(..) | ImportSpecifier::Namespace(..) => false,
        }
    }

    pub fn local(&self) -> &Ident {
        match self {
            ImportSpecifier::Named(named) => &named.local,
            ImportSpecifier::Default(default) => &default.local,
            ImportSpecifier::Namespace(ns) => &ns.local,
        }
    }

    pub fn local_mut(&mut self) -> &mut Ident {
        match self {
            ImportSpecifier::Named(named) => &mut named.local,
            ImportSpecifier::Default(default) => &mut default.local,
            ImportSpecifier::Namespace(ns) => &mut ns.local,
        }
    }
}

/// e.g. `import foo from 'mod.js'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportDefaultSpecifier {
    pub span: Span,

    pub local: Ident,
}

impl crate::common::Spanned for ImportDefaultSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
/// e.g. `import * as foo from 'mod.js'`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportStarAsSpecifier {
    pub span: Span,

    pub local: Ident,
}

impl crate::common::Spanned for ImportStarAsSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
/// e.g. local = foo, imported = None `import { foo } from 'mod.js'`
/// e.g. local = bar, imported = Some(foo) for `import { foo as bar } from
/// 'mod.js'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportNamedSpecifier {
    pub span: Span,

    pub local: Ident,

    pub imported: Option<ModuleExportName>,

    pub is_type_only: bool,
}

impl crate::common::Spanned for ImportNamedSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExportSpecifier {
    Namespace(ExportNamespaceSpecifier),

    Default(ExportDefaultSpecifier),

    Named(ExportNamedSpecifier),
}

impl crate::common::Spanned for ExportSpecifier {
    fn span(&self) -> crate::common::Span {
        match self {
            ExportSpecifier::Namespace(f0) => crate::common::Spanned::span(f0),
            ExportSpecifier::Default(f0) => crate::common::Spanned::span(f0),
            ExportSpecifier::Named(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ExportNamespaceSpecifier> for ExportSpecifier {
    fn from(v: ExportNamespaceSpecifier) -> Self {
        ExportSpecifier::Namespace(v)
    }
}

impl From<ExportDefaultSpecifier> for ExportSpecifier {
    fn from(v: ExportDefaultSpecifier) -> Self {
        ExportSpecifier::Default(v)
    }
}

impl From<ExportNamedSpecifier> for ExportSpecifier {
    fn from(v: ExportNamedSpecifier) -> Self {
        ExportSpecifier::Named(v)
    }
}

/// `export * as foo from 'src';`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportNamespaceSpecifier {
    pub span: Span,

    pub name: ModuleExportName,
}

impl crate::common::Spanned for ExportNamespaceSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

// export v from 'mod';
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDefaultSpecifier {
    pub exported: Ident,
}

impl crate::common::Spanned for ExportDefaultSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.exported)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportNamedSpecifier {
    pub span: Span,
    /// `foo` in `export { foo as bar }`
    pub orig: ModuleExportName,
    /// `Some(bar)` in `export { foo as bar }`
    pub exported: Option<ModuleExportName>,
    /// `type` in `export { type foo as bar }`
    pub is_type_only: bool,
}

impl crate::common::Spanned for ExportNamedSpecifier {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
// https://tc39.es/ecma262/#prod-ModuleExportName
pub enum ModuleExportName {
    Ident(Ident),

    Str(Str),
}

impl crate::common::Spanned for ModuleExportName {
    fn span(&self) -> crate::common::Span {
        match self {
            ModuleExportName::Ident(f0) => crate::common::Spanned::span(f0),
            ModuleExportName::Str(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Ident> for ModuleExportName {
    fn from(v: Ident) -> Self {
        ModuleExportName::Ident(v)
    }
}

impl From<Str> for ModuleExportName {
    fn from(v: Str) -> Self {
        ModuleExportName::Str(v)
    }
}

bridge_from!(ModuleExportName, Ident, BindingIdent);
bridge_from!(ModuleExportName, Ident, IdentName);

impl ModuleExportName {
    /// Get the atom of the export name.
    ///
    /// If the name is a string literal that has ill-formed UTF16, it will be
    /// converted to a UTF-8 valid string using lossy conversion (Unpaired
    /// surrogates are replaced with Replacement Character).  This is
    /// a SyntaxError if it's fully complied to the spec.
    /// See: https://tc39.es/ecma262/#sec-module-semantics-static-semantics-early-errors
    pub fn atom(&self) -> Cow<'_, Atom> {
        match self {
            ModuleExportName::Ident(i) => Cow::Borrowed(&i.sym),
            ModuleExportName::Str(s) => match s.value.clone().try_into_atom() {
                Ok(atom) => Cow::Owned(atom),
                Err(original) => Cow::Owned(Atom::from(&*original.to_string_lossy())),
            },
        }
    }
}
