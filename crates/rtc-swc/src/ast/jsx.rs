use crate::atoms::{Atom, Wtf8Atom};
use crate::common::Span;

use crate::ast::{
    IdentName, Str,
    expr::{Expr, SpreadElement},
    ident::Ident,
    typescript::TsTypeParamInstantiation,
};

/// Used for `obj` property of `JSXMemberExpr`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum JSXObject {
    JSXMemberExpr(Box<JSXMemberExpr>),

    Ident(Ident),
}

impl JSXObject {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXMemberExpr {
    pub span: Span,

    pub obj: JSXObject,

    pub prop: IdentName,
}

impl crate::common::Spanned for JSXMemberExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// XML-based namespace syntax:
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXNamespacedName {
    pub span: Span,
    pub ns: IdentName,
    pub name: IdentName,
}

impl crate::common::Spanned for JSXNamespacedName {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct JSXEmptyExpr {
    pub span: Span,
}

impl crate::common::Spanned for JSXEmptyExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXExprContainer {
    pub span: Span,
    pub expr: JSXExpr,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum JSXExpr {
    JSXEmptyExpr(JSXEmptyExpr),

    Expr(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXSpreadChild {
    pub span: Span,
    pub expr: Box<Expr>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXElementName {
    Ident(Ident),

    JSXMemberExpr(JSXMemberExpr),

    JSXNamespacedName(JSXNamespacedName),
}

impl crate::common::Spanned for JSXElementName {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXElementName::Ident(f0) => crate::common::Spanned::span(f0),
            JSXElementName::JSXMemberExpr(f0) => crate::common::Spanned::span(f0),
            JSXElementName::JSXNamespacedName(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Ident> for JSXElementName {
    fn from(v: Ident) -> Self {
        JSXElementName::Ident(v)
    }
}

impl From<JSXMemberExpr> for JSXElementName {
    fn from(v: JSXMemberExpr) -> Self {
        JSXElementName::JSXMemberExpr(v)
    }
}

impl From<JSXNamespacedName> for JSXElementName {
    fn from(v: JSXNamespacedName) -> Self {
        JSXElementName::JSXNamespacedName(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXOpeningElement {
    pub name: JSXElementName,

    pub span: Span,

    pub attrs: Vec<JSXAttrOrSpread>,

    pub self_closing: bool,

    /// Note: This field's name is different from one from babel because it is
    /// misleading
    pub type_args: Option<Box<TsTypeParamInstantiation>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum JSXAttrOrSpread {
    JSXAttr(JSXAttr),

    SpreadElement(SpreadElement),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXClosingElement {
    pub span: Span,
    pub name: JSXElementName,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXAttr {
    pub span: Span,
    pub name: JSXAttrName,
    /// Babel uses Expr instead of JSXAttrValue
    pub value: Option<JSXAttrValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXAttrName {
    Ident(IdentName),

    JSXNamespacedName(JSXNamespacedName),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXAttrValue {
    Str(Str),

    JSXExprContainer(JSXExprContainer),

    JSXElement(Box<JSXElement>),

    JSXFragment(JSXFragment),
}

impl From<JSXExprContainer> for JSXAttrValue {
    fn from(v: JSXExprContainer) -> Self {
        JSXAttrValue::JSXExprContainer(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXText {
    pub span: Span,
    pub value: Wtf8Atom,
    pub raw: Atom,
}

impl crate::common::Spanned for JSXText {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXElement {
    pub span: Span,
    pub opening: JSXOpeningElement,
    pub children: Vec<JSXElementChild>,
    pub closing: Option<JSXClosingElement>,
}

impl crate::common::Spanned for JSXElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXElementChild {
    JSXText(JSXText),

    JSXExprContainer(JSXExprContainer),

    JSXSpreadChild(JSXSpreadChild),

    JSXElement(Box<JSXElement>),

    JSXFragment(JSXFragment),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXFragment {
    pub span: Span,

    pub opening: JSXOpeningFragment,

    pub children: Vec<JSXElementChild>,

    pub closing: JSXClosingFragment,
}

impl crate::common::Spanned for JSXFragment {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct JSXOpeningFragment {
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct JSXClosingFragment {
    pub span: Span,
}
