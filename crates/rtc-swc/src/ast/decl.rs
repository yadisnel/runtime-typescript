use crate::common::{DUMMY_SP, Span, SyntaxContext, util::take::Take};

use crate::ast::{
    class::Class,
    expr::Expr,
    function::Function,
    ident::Ident,
    pat::Pat,
    typescript::{TsEnumDecl, TsInterfaceDecl, TsModuleDecl, TsTypeAliasDecl},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Decl {
    Class(ClassDecl),

    Fn(FnDecl),

    Var(Box<VarDecl>),

    Using(Box<UsingDecl>),

    TsInterface(Box<TsInterfaceDecl>),

    TsTypeAlias(Box<TsTypeAliasDecl>),

    TsEnum(Box<TsEnumDecl>),

    TsModule(Box<TsModuleDecl>),
}

impl crate::common::Spanned for Decl {
    fn span(&self) -> crate::common::Span {
        match self {
            Decl::Class(f0) => crate::common::Spanned::span(f0),
            Decl::Fn(f0) => crate::common::Spanned::span(f0),
            Decl::Var(f0) => crate::common::Spanned::span(f0),
            Decl::Using(f0) => crate::common::Spanned::span(f0),
            Decl::TsInterface(f0) => crate::common::Spanned::span(f0),
            Decl::TsTypeAlias(f0) => crate::common::Spanned::span(f0),
            Decl::TsEnum(f0) => crate::common::Spanned::span(f0),
            Decl::TsModule(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<ClassDecl> for Decl {
    fn from(v: ClassDecl) -> Self {
        Decl::Class(v)
    }
}

impl From<FnDecl> for Decl {
    fn from(v: FnDecl) -> Self {
        Decl::Fn(v)
    }
}

impl From<Box<VarDecl>> for Decl {
    fn from(v: Box<VarDecl>) -> Self {
        Decl::Var(v)
    }
}

impl From<Box<UsingDecl>> for Decl {
    fn from(v: Box<UsingDecl>) -> Self {
        Decl::Using(v)
    }
}

impl From<Box<TsInterfaceDecl>> for Decl {
    fn from(v: Box<TsInterfaceDecl>) -> Self {
        Decl::TsInterface(v)
    }
}

impl From<Box<TsTypeAliasDecl>> for Decl {
    fn from(v: Box<TsTypeAliasDecl>) -> Self {
        Decl::TsTypeAlias(v)
    }
}

impl From<Box<TsEnumDecl>> for Decl {
    fn from(v: Box<TsEnumDecl>) -> Self {
        Decl::TsEnum(v)
    }
}

impl From<Box<TsModuleDecl>> for Decl {
    fn from(v: Box<TsModuleDecl>) -> Self {
        Decl::TsModule(v)
    }
}

boxed!(
    Decl,
    [
        VarDecl,
        UsingDecl,
        TsInterfaceDecl,
        TsTypeAliasDecl,
        TsEnumDecl,
        TsModuleDecl
    ]
);

macro_rules! decl_from {
    ($($variant_ty:ty),*) => {
        $(
            bridge_from!(crate::ast::Stmt, Decl, $variant_ty);
            bridge_from!(crate::ast::ModuleItem, crate::ast::Stmt, $variant_ty);
        )*
    };
}

decl_from!(
    ClassDecl,
    FnDecl,
    VarDecl,
    UsingDecl,
    TsInterfaceDecl,
    TsTypeAliasDecl,
    TsEnumDecl,
    TsModuleDecl
);

macro_rules! decl_from_boxed {
    ($($variant_ty:ty),*) => {
        $(
            bridge_from!(Box<crate::ast::Stmt>, Decl, $variant_ty);
            bridge_from!(Box<crate::ast::Stmt>, Decl, Box<$variant_ty>);
            bridge_from!(crate::ast::Stmt, Decl, Box<$variant_ty>);
            bridge_from!(crate::ast::ModuleItem, crate::ast::Stmt, Box<$variant_ty>);
        )*
    };
}

decl_from_boxed!(
    VarDecl,
    UsingDecl,
    TsInterfaceDecl,
    TsTypeAliasDecl,
    TsEnumDecl,
    TsModuleDecl
);

impl Take for Decl {
    fn dummy() -> Self {
        Decl::Var(Default::default())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FnDecl {
    pub ident: Ident,

    pub declare: bool,

    pub function: Box<Function>,
}

impl crate::common::Spanned for FnDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.function)
    }
}

impl Take for FnDecl {
    fn dummy() -> Self {
        FnDecl {
            ident: Take::dummy(),
            declare: Default::default(),
            function: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClassDecl {
    pub ident: Ident,

    pub declare: bool,

    pub class: Box<Class>,
}

impl crate::common::Spanned for ClassDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.class)
    }
}

impl Take for ClassDecl {
    fn dummy() -> Self {
        ClassDecl {
            ident: Take::dummy(),
            declare: Default::default(),
            class: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct VarDecl {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub kind: VarDeclKind,

    pub declare: bool,

    pub decls: Vec<VarDeclarator>,
}

impl crate::common::Spanned for VarDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for VarDecl {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Copy, Eq, PartialEq, PartialOrd, Ord, Hash, Default)]
pub enum VarDeclKind {
    /// `var`
    #[default]
    Var,
    /// `let`
    Let,
    /// `const`
    Const,
}

impl VarDeclKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            VarDeclKind::Var => "var",
            VarDeclKind::Let => "let",
            VarDeclKind::Const => "const",
        }
    }
}

impl std::str::FromStr for VarDeclKind {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "var" => Ok(VarDeclKind::Var),
            "let" => Ok(VarDeclKind::Let),
            "const" => Ok(VarDeclKind::Const),
            _ => Err(()),
        }
    }
}

impl std::fmt::Debug for VarDeclKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl std::fmt::Display for VarDeclKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.as_str(), f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VarDeclarator {
    pub span: Span,
    pub name: Pat,

    /// Initialization expression.
    pub init: Option<Box<Expr>>,

    /// Typescript only
    pub definite: bool,
}

impl crate::common::Spanned for VarDeclarator {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for VarDeclarator {
    fn dummy() -> Self {
        VarDeclarator {
            span: DUMMY_SP,
            name: Take::dummy(),
            init: Take::dummy(),
            definite: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct UsingDecl {
    pub span: Span,

    pub is_await: bool,

    pub decls: Vec<VarDeclarator>,
}

impl crate::common::Spanned for UsingDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for UsingDecl {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            is_await: Default::default(),
            decls: Take::dummy(),
        }
    }
}
