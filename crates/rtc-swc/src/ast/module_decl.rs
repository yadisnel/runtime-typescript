use crate::common::Span;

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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDecl {
    pub span: Span,

    pub decl: Decl,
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

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum ImportPhase {
    #[default]
    Evaluation,
    Source,
    Defer,
}

/// `export * from 'mod'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportAll {
    pub span: Span,

    pub src: Box<Str>,

    pub type_only: bool,

    pub with: Option<Box<ObjectLit>>,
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDefaultDecl {
    pub span: Span,

    pub decl: DefaultDecl,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DefaultDecl {
    Class(ClassExpr),

    Fn(FnExpr),

    TsInterfaceDecl(Box<TsInterfaceDecl>),
}

impl From<Box<TsInterfaceDecl>> for DefaultDecl {
    fn from(v: Box<TsInterfaceDecl>) -> Self {
        DefaultDecl::TsInterfaceDecl(v)
    }
}

impl DefaultDecl {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ImportSpecifier {
    Named(ImportNamedSpecifier),

    Default(ImportDefaultSpecifier),

    Namespace(ImportStarAsSpecifier),
}

impl ImportSpecifier {}

/// e.g. `import foo from 'mod.js'`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportDefaultSpecifier {
    pub span: Span,

    pub local: Ident,
}

/// e.g. `import * as foo from 'mod.js'`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImportStarAsSpecifier {
    pub span: Span,

    pub local: Ident,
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExportSpecifier {
    Namespace(ExportNamespaceSpecifier),

    Default(ExportDefaultSpecifier),

    Named(ExportNamedSpecifier),
}

/// `export * as foo from 'src';`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportNamespaceSpecifier {
    pub span: Span,

    pub name: ModuleExportName,
}

// export v from 'mod';
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExportDefaultSpecifier {
    pub exported: Ident,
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

impl ModuleExportName {}
