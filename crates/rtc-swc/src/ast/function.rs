use crate::common::{DUMMY_SP, Span, SyntaxContext, util::take::Take};

use crate::ast::{
    class::Decorator,
    pat::Pat,
    stmt::Stmt,
    typescript::{TsParamProp, TsThisParam, TsTypeAnn, TsTypeParamDecl},
};

/// Common parts of function and method.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Function {
    /// TypeScript or Flow `this` parameter, which is not part of the runtime
    /// parameter list.
    pub this_param: Option<Box<TsThisParam>>,

    pub params: Vec<Param>,

    pub decorators: Vec<Decorator>,

    pub span: Span,

    pub ctxt: SyntaxContext,

    pub body: Option<FunctionBody>,

    /// if it's a generator.
    pub is_generator: bool,

    /// if it's an async function.
    pub is_async: bool,

    pub type_params: Option<Box<TsTypeParamDecl>>,

    pub return_type: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for Function {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Function {
    fn dummy() -> Self {
        Function {
            ..Default::default()
        }
    }
}

/// The braced body of a function, method, constructor, or block-bodied arrow
/// function.
///
/// Unlike [`crate::ast::BlockStmt`], a function body does not introduce an
/// additional block scope. Its statements are evaluated in the scope created
/// by the owning function-like node.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct FunctionBody {
    /// Span including the braces.
    pub span: Span,

    pub stmts: Vec<Stmt>,
}

impl crate::common::Spanned for FunctionBody {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for FunctionBody {
    fn dummy() -> Self {
        FunctionBody {
            span: DUMMY_SP,
            stmts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Param {
    pub span: Span,
    pub decorators: Vec<Decorator>,
    pub pat: Pat,
}

impl crate::common::Spanned for Param {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl From<Pat> for Param {
    fn from(pat: Pat) -> Self {
        Self {
            span: DUMMY_SP,
            decorators: Default::default(),
            pat,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ParamOrTsParamProp {
    TsParamProp(TsParamProp),

    Param(Param),
}

impl crate::common::Spanned for ParamOrTsParamProp {
    fn span(&self) -> crate::common::Span {
        match self {
            ParamOrTsParamProp::TsParamProp(f0) => crate::common::Spanned::span(f0),
            ParamOrTsParamProp::Param(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsParamProp> for ParamOrTsParamProp {
    fn from(v: TsParamProp) -> Self {
        ParamOrTsParamProp::TsParamProp(v)
    }
}

impl From<Param> for ParamOrTsParamProp {
    fn from(v: Param) -> Self {
        ParamOrTsParamProp::Param(v)
    }
}

impl ParamOrTsParamProp {
    pub fn is_ts_param_prop(&self) -> bool {
        matches!(self, ParamOrTsParamProp::TsParamProp(..))
    }
}
