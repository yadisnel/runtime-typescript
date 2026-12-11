use crate::common::{DUMMY_SP, Span, util::take::Take};

use crate::ast::{
    Id, IdentName, Invalid,
    expr::Expr,
    ident::{BindingIdent, Ident},
    prop::PropName,
    typescript::TsTypeAnn,
};

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Pat {
    Ident(BindingIdent),

    Array(ArrayPat),

    Rest(RestPat),

    Object(ObjectPat),

    Assign(AssignPat),

    Invalid(Invalid),

    /// Only for for-in / for-of loops. This is *syntactically* valid.
    Expr(Box<Expr>),
}

impl crate::common::Spanned for Pat {
    fn span(&self) -> crate::common::Span {
        match self {
            Pat::Ident(f0) => crate::common::Spanned::span(f0),
            Pat::Array(f0) => crate::common::Spanned::span(f0),
            Pat::Rest(f0) => crate::common::Spanned::span(f0),
            Pat::Object(f0) => crate::common::Spanned::span(f0),
            Pat::Assign(f0) => crate::common::Spanned::span(f0),
            Pat::Invalid(f0) => crate::common::Spanned::span(f0),
            Pat::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<BindingIdent> for Pat {
    fn from(v: BindingIdent) -> Self {
        Pat::Ident(v)
    }
}

impl From<ArrayPat> for Pat {
    fn from(v: ArrayPat) -> Self {
        Pat::Array(v)
    }
}

impl From<RestPat> for Pat {
    fn from(v: RestPat) -> Self {
        Pat::Rest(v)
    }
}

impl From<ObjectPat> for Pat {
    fn from(v: ObjectPat) -> Self {
        Pat::Object(v)
    }
}

impl From<AssignPat> for Pat {
    fn from(v: AssignPat) -> Self {
        Pat::Assign(v)
    }
}

impl From<Invalid> for Pat {
    fn from(v: Invalid) -> Self {
        Pat::Invalid(v)
    }
}

impl From<Box<Expr>> for Pat {
    fn from(v: Box<Expr>) -> Self {
        Pat::Expr(v)
    }
}

impl Pat {
    pub fn as_ident(&self) -> Option<&BindingIdent> {
        match self {
            Pat::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut BindingIdent> {
        match self {
            Pat::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_expr(&self) -> Option<&Expr> {
        match self {
            Pat::Expr(v) => Some(v),
            _ => None,
        }
    }
}

// Implement Clone without inline to avoid multiple copies of the
// implementation.
impl Clone for Pat {
    fn clone(&self) -> Self {
        use Pat::*;
        match self {
            Ident(p) => Ident(p.clone()),
            Array(p) => Array(p.clone()),
            Rest(p) => Rest(p.clone()),
            Object(p) => Object(p.clone()),
            Assign(p) => Assign(p.clone()),
            Invalid(p) => Invalid(*p),
            Expr(p) => Expr(p.clone()),
        }
    }
}

impl Default for Pat {
    fn default() -> Self {
        Invalid { span: DUMMY_SP }.into()
    }
}
impl Take for Pat {
    fn dummy() -> Self {
        Default::default()
    }
}

bridge_pat_from!(BindingIdent, Ident);
bridge_pat_from!(BindingIdent, IdentName);
bridge_pat_from!(BindingIdent, Id);

macro_rules! pat_to_other {
    ($T:ty) => {
        bridge_from!(crate::ast::Param, crate::ast::Pat, $T);
        bridge_from!(Box<crate::ast::Pat>, crate::ast::Pat, $T);
    };
}

pat_to_other!(BindingIdent);
pat_to_other!(ArrayPat);
pat_to_other!(ObjectPat);
pat_to_other!(AssignPat);
pat_to_other!(RestPat);
pat_to_other!(Box<Expr>);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArrayPat {
    pub span: Span,

    pub elems: Vec<Option<Pat>>,

    /// Only in an ambient context
    pub optional: bool,

    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for ArrayPat {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ObjectPat {
    pub span: Span,

    pub props: Vec<ObjectPatProp>,

    /// Only in an ambient context
    pub optional: bool,

    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for ObjectPat {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AssignPat {
    pub span: Span,

    pub left: Box<Pat>,

    pub right: Box<Expr>,
}

impl crate::common::Spanned for AssignPat {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// EsTree `RestElement`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RestPat {
    pub span: Span,

    pub dot3_token: Span,

    pub arg: Box<Pat>,

    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for RestPat {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ObjectPatProp {
    KeyValue(KeyValuePatProp),

    Assign(AssignPatProp),

    Rest(RestPat),
}

impl crate::common::Spanned for ObjectPatProp {
    fn span(&self) -> crate::common::Span {
        match self {
            ObjectPatProp::KeyValue(f0) => crate::common::Spanned::span(f0),
            ObjectPatProp::Assign(f0) => crate::common::Spanned::span(f0),
            ObjectPatProp::Rest(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<KeyValuePatProp> for ObjectPatProp {
    fn from(v: KeyValuePatProp) -> Self {
        ObjectPatProp::KeyValue(v)
    }
}

impl From<AssignPatProp> for ObjectPatProp {
    fn from(v: AssignPatProp) -> Self {
        ObjectPatProp::Assign(v)
    }
}

impl From<RestPat> for ObjectPatProp {
    fn from(v: RestPat) -> Self {
        ObjectPatProp::Rest(v)
    }
}

/// `{key: value}`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyValuePatProp {
    pub key: PropName,

    pub value: Box<Pat>,
}

impl crate::common::Spanned for KeyValuePatProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.key)
            .with_hi(crate::common::Spanned::span(&self.value).hi())
    }
}
/// `{key}` or `{key = value}`
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AssignPatProp {
    pub span: Span,
    /// Note: This type is to help implementing visitor and the field `type_ann`
    /// is always [None].
    pub key: BindingIdent,

    pub value: Option<Box<Expr>>,
}

impl crate::common::Spanned for AssignPatProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
