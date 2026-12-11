use crate::common::{Span, SyntaxContext, util::take::Take};

use crate::ast::{
    BigInt, ComputedPropName, EmptyStmt, Id, Ident, IdentName, Number,
    expr::Expr,
    function::{Function, FunctionBody, ParamOrTsParamProp},
    ident::PrivateName,
    prop::PropName,
    stmt::BlockStmt,
    typescript::{
        Accessibility, TsExprWithTypeArgs, TsIndexSignature, TsTypeAnn, TsTypeParamDecl,
        TsTypeParamInstantiation,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Class {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub decorators: Vec<Decorator>,

    pub body: Vec<ClassMember>,

    pub super_class: Option<Box<Expr>>,

    pub is_abstract: bool,

    pub type_params: Option<Box<TsTypeParamDecl>>,

    pub super_type_params: Option<Box<TsTypeParamInstantiation>>,

    /// Typescript extension.
    pub implements: Vec<TsExprWithTypeArgs>,
}

impl crate::common::Spanned for Class {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for Class {
    fn dummy() -> Self {
        Class {
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClassMember {
    Constructor(Constructor),
    /// `es2015`
    Method(ClassMethod),

    PrivateMethod(PrivateMethod),
    /// stage 0 / Typescript
    ClassProp(ClassProp),

    PrivateProp(PrivateProp),

    TsIndexSignature(TsIndexSignature),

    Empty(EmptyStmt),

    /// Stage 3
    StaticBlock(StaticBlock),

    /// Stage 3
    AutoAccessor(AutoAccessor),
}

impl From<ClassMethod> for ClassMember {
    fn from(v: ClassMethod) -> Self {
        ClassMember::Method(v)
    }
}

impl From<PrivateMethod> for ClassMember {
    fn from(v: PrivateMethod) -> Self {
        ClassMember::PrivateMethod(v)
    }
}

impl From<ClassProp> for ClassMember {
    fn from(v: ClassProp) -> Self {
        ClassMember::ClassProp(v)
    }
}

impl From<PrivateProp> for ClassMember {
    fn from(v: PrivateProp) -> Self {
        ClassMember::PrivateProp(v)
    }
}

impl From<TsIndexSignature> for ClassMember {
    fn from(v: TsIndexSignature) -> Self {
        ClassMember::TsIndexSignature(v)
    }
}

impl From<StaticBlock> for ClassMember {
    fn from(v: StaticBlock) -> Self {
        ClassMember::StaticBlock(v)
    }
}

impl ClassMember {}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ClassProp {
    pub span: Span,

    pub key: PropName,

    pub value: Option<Box<Expr>>,

    pub type_ann: Option<Box<TsTypeAnn>>,

    pub is_static: bool,

    pub decorators: Vec<Decorator>,

    /// Typescript extension.
    pub accessibility: Option<Accessibility>,

    /// Typescript extension.
    pub is_abstract: bool,

    pub is_optional: bool,

    pub is_override: bool,

    pub readonly: bool,

    pub declare: bool,

    pub definite: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct PrivateProp {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub key: PrivateName,

    pub value: Option<Box<Expr>>,

    pub type_ann: Option<Box<TsTypeAnn>>,

    pub is_static: bool,

    pub decorators: Vec<Decorator>,

    /// Typescript extension.
    pub accessibility: Option<Accessibility>,

    pub is_optional: bool,

    pub is_override: bool,

    pub readonly: bool,

    pub definite: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ClassMethod {
    pub span: Span,
    pub key: PropName,
    pub function: Box<Function>,
    pub kind: MethodKind,
    pub is_static: bool,
    #[doc = r" Typescript extension."]
    pub accessibility: Option<Accessibility>,
    #[doc = r" Typescript extension."]
    pub is_abstract: bool,
    pub is_optional: bool,
    pub is_override: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct PrivateMethod {
    pub span: Span,
    pub key: PrivateName,
    pub function: Box<Function>,
    pub kind: MethodKind,
    pub is_static: bool,
    #[doc = r" Typescript extension."]
    pub accessibility: Option<Accessibility>,
    #[doc = r" Typescript extension."]
    pub is_abstract: bool,
    pub is_optional: bool,
    pub is_override: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Constructor {
    pub span: Span,

    pub ctxt: SyntaxContext,

    pub key: PropName,

    pub params: Vec<ParamOrTsParamProp>,

    pub body: Option<FunctionBody>,

    pub accessibility: Option<Accessibility>,

    pub is_optional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Decorator {
    pub span: Span,

    pub expr: Box<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MethodKind {
    #[default]
    Method,
    Getter,
    Setter,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct StaticBlock {
    pub span: Span,
    pub body: BlockStmt,
}

/// Either a private name or a public name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Private(PrivateName),

    Public(PropName),
}

impl crate::common::Spanned for Key {
    fn span(&self) -> crate::common::Span {
        match self {
            Key::Private(f0) => crate::common::Spanned::span(f0),
            Key::Public(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<PrivateName> for Key {
    fn from(v: PrivateName) -> Self {
        Key::Private(v)
    }
}

impl From<PropName> for Key {
    fn from(v: PropName) -> Self {
        Key::Public(v)
    }
}

impl Key {
    pub fn is_private(&self) -> bool {
        matches!(self, Key::Private(..))
    }
}

bridge_from!(Key, IdentName, Ident);
bridge_from!(Key, PropName, IdentName);
bridge_from!(Key, PropName, Id);
bridge_from!(Key, PropName, Number);
bridge_from!(Key, PropName, ComputedPropName);
bridge_from!(Key, PropName, BigInt);

impl Default for Key {
    fn default() -> Self {
        Key::Public(Default::default())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct AutoAccessor {
    pub span: Span,

    pub key: Key,

    pub value: Option<Box<Expr>>,

    pub type_ann: Option<Box<TsTypeAnn>>,

    pub is_static: bool,

    pub decorators: Vec<Decorator>,

    /// Typescript extension.
    pub accessibility: Option<Accessibility>,

    pub is_abstract: bool,

    pub is_override: bool,

    pub definite: bool,
}
