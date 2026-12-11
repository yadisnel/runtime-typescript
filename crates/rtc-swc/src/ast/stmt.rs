use crate::common::{DUMMY_SP, Span, SyntaxContext, util::take::Take};

use crate::ast::{
    Ident, Lit, Str, UsingDecl,
    decl::{Decl, VarDecl},
    expr::Expr,
    pat::Pat,
};

/// Use when only block statements are allowed.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct BlockStmt {
    /// Span including the braces.
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub stmts: Vec<Stmt>,
}

impl crate::common::Spanned for BlockStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for BlockStmt {
    fn dummy() -> Self {
        BlockStmt {
            span: DUMMY_SP,
            stmts: Vec::new(),
            ctxt: Default::default(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Stmt {
    Block(BlockStmt),

    Empty(EmptyStmt),

    Debugger(DebuggerStmt),

    With(WithStmt),

    Return(ReturnStmt),

    Labeled(LabeledStmt),

    Break(BreakStmt),

    Continue(ContinueStmt),

    If(IfStmt),

    Switch(SwitchStmt),

    Throw(ThrowStmt),

    /// A try statement. If handler is null then finalizer must be a BlockStmt.
    Try(Box<TryStmt>),

    While(WhileStmt),

    DoWhile(DoWhileStmt),

    For(ForStmt),

    ForIn(ForInStmt),

    ForOf(ForOfStmt),

    Decl(Decl),

    Expr(ExprStmt),
}

impl crate::common::Spanned for Stmt {
    fn span(&self) -> crate::common::Span {
        match self {
            Stmt::Block(f0) => crate::common::Spanned::span(f0),
            Stmt::Empty(f0) => crate::common::Spanned::span(f0),
            Stmt::Debugger(f0) => crate::common::Spanned::span(f0),
            Stmt::With(f0) => crate::common::Spanned::span(f0),
            Stmt::Return(f0) => crate::common::Spanned::span(f0),
            Stmt::Labeled(f0) => crate::common::Spanned::span(f0),
            Stmt::Break(f0) => crate::common::Spanned::span(f0),
            Stmt::Continue(f0) => crate::common::Spanned::span(f0),
            Stmt::If(f0) => crate::common::Spanned::span(f0),
            Stmt::Switch(f0) => crate::common::Spanned::span(f0),
            Stmt::Throw(f0) => crate::common::Spanned::span(f0),
            Stmt::Try(f0) => crate::common::Spanned::span(f0),
            Stmt::While(f0) => crate::common::Spanned::span(f0),
            Stmt::DoWhile(f0) => crate::common::Spanned::span(f0),
            Stmt::For(f0) => crate::common::Spanned::span(f0),
            Stmt::ForIn(f0) => crate::common::Spanned::span(f0),
            Stmt::ForOf(f0) => crate::common::Spanned::span(f0),
            Stmt::Decl(f0) => crate::common::Spanned::span(f0),
            Stmt::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<BlockStmt> for Stmt {
    fn from(v: BlockStmt) -> Self {
        Stmt::Block(v)
    }
}

impl From<EmptyStmt> for Stmt {
    fn from(v: EmptyStmt) -> Self {
        Stmt::Empty(v)
    }
}

impl From<DebuggerStmt> for Stmt {
    fn from(v: DebuggerStmt) -> Self {
        Stmt::Debugger(v)
    }
}

impl From<WithStmt> for Stmt {
    fn from(v: WithStmt) -> Self {
        Stmt::With(v)
    }
}

impl From<ReturnStmt> for Stmt {
    fn from(v: ReturnStmt) -> Self {
        Stmt::Return(v)
    }
}

impl From<LabeledStmt> for Stmt {
    fn from(v: LabeledStmt) -> Self {
        Stmt::Labeled(v)
    }
}

impl From<BreakStmt> for Stmt {
    fn from(v: BreakStmt) -> Self {
        Stmt::Break(v)
    }
}

impl From<ContinueStmt> for Stmt {
    fn from(v: ContinueStmt) -> Self {
        Stmt::Continue(v)
    }
}

impl From<IfStmt> for Stmt {
    fn from(v: IfStmt) -> Self {
        Stmt::If(v)
    }
}

impl From<SwitchStmt> for Stmt {
    fn from(v: SwitchStmt) -> Self {
        Stmt::Switch(v)
    }
}

impl From<ThrowStmt> for Stmt {
    fn from(v: ThrowStmt) -> Self {
        Stmt::Throw(v)
    }
}

impl From<Box<TryStmt>> for Stmt {
    fn from(v: Box<TryStmt>) -> Self {
        Stmt::Try(v)
    }
}

impl From<WhileStmt> for Stmt {
    fn from(v: WhileStmt) -> Self {
        Stmt::While(v)
    }
}

impl From<DoWhileStmt> for Stmt {
    fn from(v: DoWhileStmt) -> Self {
        Stmt::DoWhile(v)
    }
}

impl From<ForStmt> for Stmt {
    fn from(v: ForStmt) -> Self {
        Stmt::For(v)
    }
}

impl From<ForInStmt> for Stmt {
    fn from(v: ForInStmt) -> Self {
        Stmt::ForIn(v)
    }
}

impl From<ForOfStmt> for Stmt {
    fn from(v: ForOfStmt) -> Self {
        Stmt::ForOf(v)
    }
}

impl From<Decl> for Stmt {
    fn from(v: Decl) -> Self {
        Stmt::Decl(v)
    }
}

impl From<ExprStmt> for Stmt {
    fn from(v: ExprStmt) -> Self {
        Stmt::Expr(v)
    }
}

impl Stmt {
    pub fn is_empty(&self) -> bool {
        matches!(self, Stmt::Empty(..))
    }

    pub fn as_expr(&self) -> Option<&ExprStmt> {
        match self {
            Stmt::Expr(v) => Some(v),
            _ => None,
        }
    }
}

boxed!(Stmt, [TryStmt]);

macro_rules! stmt_from {
    ($($varant_ty:ty),*) => {
        $(
            bridge_from!(Box<crate::ast::Stmt>, crate::ast::Stmt, $varant_ty);
            bridge_from!(crate::ast::ModuleItem, crate::ast::Stmt, $varant_ty);
        )*
    };
}

stmt_from!(
    ExprStmt,
    BlockStmt,
    EmptyStmt,
    DebuggerStmt,
    WithStmt,
    ReturnStmt,
    LabeledStmt,
    BreakStmt,
    ContinueStmt,
    IfStmt,
    SwitchStmt,
    ThrowStmt,
    TryStmt,
    WhileStmt,
    DoWhileStmt,
    ForStmt,
    ForInStmt,
    ForOfStmt,
    Decl
);

impl Stmt {
    pub fn is_use_strict(&self) -> bool {
        match self {
            Stmt::Expr(expr) => match *expr.expr {
                Expr::Lit(Lit::Str(Str { ref raw, .. })) => {
                    matches!(raw, Some(value) if value == "\"use strict\"" || value == "'use strict'")
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Returns true if the statement does not prevent the directives below
    /// `self` from being directives.
    pub fn can_precede_directive(&self) -> bool {
        match self {
            Stmt::Expr(expr) => matches!(*expr.expr, Expr::Lit(Lit::Str(_))),
            _ => false,
        }
    }
}

// Memory layout depedns on the version of rustc.
// #[cfg(target_pointer_width = "64")]
// assert_eq_size!(Stmt, [u8; 56]);

// Implement Clone without inline to avoid multiple copies of the
// implementation.
impl Clone for Stmt {
    fn clone(&self) -> Self {
        use Stmt::*;
        match self {
            Block(s) => Block(s.clone()),
            Empty(s) => Empty(*s),
            Debugger(s) => Debugger(*s),
            With(s) => With(s.clone()),
            Return(s) => Return(s.clone()),
            Labeled(s) => Labeled(s.clone()),
            Break(s) => Break(s.clone()),
            Continue(s) => Continue(s.clone()),
            If(s) => If(s.clone()),
            Switch(s) => Switch(s.clone()),
            Throw(s) => Throw(s.clone()),
            Try(s) => Try(s.clone()),
            While(s) => While(s.clone()),
            DoWhile(s) => DoWhile(s.clone()),
            For(s) => For(s.clone()),
            ForIn(s) => ForIn(s.clone()),
            ForOf(s) => ForOf(s.clone()),
            Decl(s) => Decl(s.clone()),
            Expr(s) => Expr(s.clone()),
        }
    }
}

impl Default for Stmt {
    fn default() -> Self {
        Self::Empty(EmptyStmt { span: DUMMY_SP })
    }
}

impl Take for Stmt {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ExprStmt {
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for ExprStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct EmptyStmt {
    /// Span of semicolon.
    pub span: Span,
}

impl crate::common::Spanned for EmptyStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct DebuggerStmt {
    pub span: Span,
}

impl crate::common::Spanned for DebuggerStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct WithStmt {
    pub span: Span,
    pub obj: Box<Expr>,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for WithStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ReturnStmt {
    pub span: Span,
    pub arg: Option<Box<Expr>>,
}

impl crate::common::Spanned for ReturnStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct LabeledStmt {
    pub span: Span,
    pub label: Ident,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for LabeledStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct BreakStmt {
    pub span: Span,
    pub label: Option<Ident>,
}

impl crate::common::Spanned for BreakStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ContinueStmt {
    pub span: Span,
    pub label: Option<Ident>,
}

impl crate::common::Spanned for ContinueStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct IfStmt {
    pub span: Span,
    pub test: Box<Expr>,

    pub cons: Box<Stmt>,

    pub alt: Option<Box<Stmt>>,
}

impl crate::common::Spanned for IfStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SwitchStmt {
    pub span: Span,
    pub body_ctxt: SyntaxContext,
    pub discriminant: Box<Expr>,
    pub cases: Vec<SwitchCase>,
}

impl crate::common::Spanned for SwitchStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ThrowStmt {
    pub span: Span,
    pub arg: Box<Expr>,
}

impl crate::common::Spanned for ThrowStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct TryStmt {
    pub span: Span,

    pub block: BlockStmt,

    pub handler: Option<CatchClause>,

    pub finalizer: Option<BlockStmt>,
}

impl crate::common::Spanned for TryStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct WhileStmt {
    pub span: Span,
    pub test: Box<Expr>,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for WhileStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct DoWhileStmt {
    pub span: Span,
    pub test: Box<Expr>,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for DoWhileStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ForStmt {
    pub span: Span,

    pub init: Option<VarDeclOrExpr>,

    pub test: Option<Box<Expr>>,

    pub update: Option<Box<Expr>>,

    pub body: Box<Stmt>,
}

impl crate::common::Spanned for ForStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ForInStmt {
    pub span: Span,
    pub left: ForHead,
    pub right: Box<Expr>,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for ForInStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ForOfStmt {
    pub span: Span,
    /// Span of the await token.
    ///
    /// es2018
    ///
    /// for-await-of statements, e.g., `for await (const x of xs) {`
    pub is_await: bool,
    pub left: ForHead,
    pub right: Box<Expr>,
    pub body: Box<Stmt>,
}

impl crate::common::Spanned for ForOfStmt {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ForOfStmt {
    fn dummy() -> Self {
        Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SwitchCase {
    pub span: Span,

    /// None for `default:`
    pub test: Option<Box<Expr>>,

    pub cons: Vec<Stmt>,
}

impl crate::common::Spanned for SwitchCase {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for SwitchCase {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            test: None,
            cons: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct CatchClause {
    pub span: Span,
    /// es2019
    ///
    /// The param is null if the catch binding is omitted. E.g., try { foo() }
    /// catch { bar() }
    pub param: Option<Pat>,

    pub body: BlockStmt,
}

impl crate::common::Spanned for CatchClause {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// A head for for-in and for-of loop.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ForHead {
    VarDecl(Box<VarDecl>),

    UsingDecl(Box<UsingDecl>),

    Pat(Box<Pat>),
}

impl crate::common::Spanned for ForHead {
    fn span(&self) -> crate::common::Span {
        match self {
            ForHead::VarDecl(f0) => crate::common::Spanned::span(f0),
            ForHead::UsingDecl(f0) => crate::common::Spanned::span(f0),
            ForHead::Pat(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Box<VarDecl>> for ForHead {
    fn from(v: Box<VarDecl>) -> Self {
        ForHead::VarDecl(v)
    }
}

impl From<Box<UsingDecl>> for ForHead {
    fn from(v: Box<UsingDecl>) -> Self {
        ForHead::UsingDecl(v)
    }
}

impl From<Box<Pat>> for ForHead {
    fn from(v: Box<Pat>) -> Self {
        ForHead::Pat(v)
    }
}

bridge_from!(ForHead, Box<VarDecl>, VarDecl);
bridge_from!(ForHead, Box<Pat>, Pat);

impl Take for ForHead {
    fn dummy() -> Self {
        Default::default()
    }
}

impl Default for ForHead {
    fn default() -> Self {
        ForHead::Pat(Take::dummy())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum VarDeclOrExpr {
    VarDecl(Box<VarDecl>),

    Expr(Box<Expr>),
}

impl crate::common::Spanned for VarDeclOrExpr {
    fn span(&self) -> crate::common::Span {
        match self {
            VarDeclOrExpr::VarDecl(f0) => crate::common::Spanned::span(f0),
            VarDeclOrExpr::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Box<VarDecl>> for VarDeclOrExpr {
    fn from(v: Box<VarDecl>) -> Self {
        VarDeclOrExpr::VarDecl(v)
    }
}

impl From<Box<Expr>> for VarDeclOrExpr {
    fn from(v: Box<Expr>) -> Self {
        VarDeclOrExpr::Expr(v)
    }
}

impl VarDeclOrExpr {
    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            VarDeclOrExpr::Expr(v) => Some(v),
            _ => None,
        }
    }
}

bridge_from!(VarDeclOrExpr, Box<VarDecl>, VarDecl);
bridge_from!(VarDeclOrExpr, Box<Expr>, Expr);

impl Take for VarDeclOrExpr {
    fn dummy() -> Self {
        VarDeclOrExpr::Expr(Take::dummy())
    }
}
