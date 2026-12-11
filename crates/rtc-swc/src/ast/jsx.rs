use crate::atoms::{Atom, Wtf8Atom};
use crate::common::{DUMMY_SP, Span, util::take::Take};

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

impl crate::common::Spanned for JSXObject {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXObject::JSXMemberExpr(f0) => crate::common::Spanned::span(f0),
            JSXObject::Ident(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Box<JSXMemberExpr>> for JSXObject {
    fn from(v: Box<JSXMemberExpr>) -> Self {
        JSXObject::JSXMemberExpr(v)
    }
}

impl From<Ident> for JSXObject {
    fn from(v: Ident) -> Self {
        JSXObject::Ident(v)
    }
}

impl JSXObject {
    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            JSXObject::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            JSXObject::Ident(v) => Some(v),
            _ => None,
        }
    }
}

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

impl crate::common::Spanned for JSXExprContainer {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum JSXExpr {
    JSXEmptyExpr(JSXEmptyExpr),

    Expr(Box<Expr>),
}

impl crate::common::Spanned for JSXExpr {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXExpr::JSXEmptyExpr(f0) => crate::common::Spanned::span(f0),
            JSXExpr::Expr(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<JSXEmptyExpr> for JSXExpr {
    fn from(v: JSXEmptyExpr) -> Self {
        JSXExpr::JSXEmptyExpr(v)
    }
}

impl From<Box<Expr>> for JSXExpr {
    fn from(v: Box<Expr>) -> Self {
        JSXExpr::Expr(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXSpreadChild {
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for JSXSpreadChild {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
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

impl Take for JSXElementName {
    fn dummy() -> Self {
        JSXElementName::Ident(Take::dummy())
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

impl crate::common::Spanned for JSXOpeningElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for JSXOpeningElement {
    fn dummy() -> Self {
        JSXOpeningElement {
            name: Take::dummy(),
            span: DUMMY_SP,
            attrs: Take::dummy(),
            self_closing: Default::default(),
            type_args: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum JSXAttrOrSpread {
    JSXAttr(JSXAttr),

    SpreadElement(SpreadElement),
}

impl crate::common::Spanned for JSXAttrOrSpread {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXAttrOrSpread::JSXAttr(f0) => crate::common::Spanned::span(f0),
            JSXAttrOrSpread::SpreadElement(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<JSXAttr> for JSXAttrOrSpread {
    fn from(v: JSXAttr) -> Self {
        JSXAttrOrSpread::JSXAttr(v)
    }
}

impl From<SpreadElement> for JSXAttrOrSpread {
    fn from(v: SpreadElement) -> Self {
        JSXAttrOrSpread::SpreadElement(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXClosingElement {
    pub span: Span,
    pub name: JSXElementName,
}

impl crate::common::Spanned for JSXClosingElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JSXAttr {
    pub span: Span,
    pub name: JSXAttrName,
    /// Babel uses Expr instead of JSXAttrValue
    pub value: Option<JSXAttrValue>,
}

impl crate::common::Spanned for JSXAttr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXAttrName {
    Ident(IdentName),

    JSXNamespacedName(JSXNamespacedName),
}

impl crate::common::Spanned for JSXAttrName {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXAttrName::Ident(f0) => crate::common::Spanned::span(f0),
            JSXAttrName::JSXNamespacedName(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<IdentName> for JSXAttrName {
    fn from(v: IdentName) -> Self {
        JSXAttrName::Ident(v)
    }
}

impl From<JSXNamespacedName> for JSXAttrName {
    fn from(v: JSXNamespacedName) -> Self {
        JSXAttrName::JSXNamespacedName(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum JSXAttrValue {
    Str(Str),

    JSXExprContainer(JSXExprContainer),

    JSXElement(Box<JSXElement>),

    JSXFragment(JSXFragment),
}

impl crate::common::Spanned for JSXAttrValue {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXAttrValue::Str(f0) => crate::common::Spanned::span(f0),
            JSXAttrValue::JSXExprContainer(f0) => crate::common::Spanned::span(f0),
            JSXAttrValue::JSXElement(f0) => crate::common::Spanned::span(f0),
            JSXAttrValue::JSXFragment(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Str> for JSXAttrValue {
    fn from(v: Str) -> Self {
        JSXAttrValue::Str(v)
    }
}

impl From<JSXExprContainer> for JSXAttrValue {
    fn from(v: JSXExprContainer) -> Self {
        JSXAttrValue::JSXExprContainer(v)
    }
}

impl From<Box<JSXElement>> for JSXAttrValue {
    fn from(v: Box<JSXElement>) -> Self {
        JSXAttrValue::JSXElement(v)
    }
}

impl From<JSXFragment> for JSXAttrValue {
    fn from(v: JSXFragment) -> Self {
        JSXAttrValue::JSXFragment(v)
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

impl Take for JSXElement {
    fn dummy() -> Self {
        JSXElement {
            span: DUMMY_SP,
            opening: Take::dummy(),
            children: Take::dummy(),
            closing: Take::dummy(),
        }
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

impl crate::common::Spanned for JSXElementChild {
    fn span(&self) -> crate::common::Span {
        match self {
            JSXElementChild::JSXText(f0) => crate::common::Spanned::span(f0),
            JSXElementChild::JSXExprContainer(f0) => crate::common::Spanned::span(f0),
            JSXElementChild::JSXSpreadChild(f0) => crate::common::Spanned::span(f0),
            JSXElementChild::JSXElement(f0) => crate::common::Spanned::span(f0),
            JSXElementChild::JSXFragment(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<JSXText> for JSXElementChild {
    fn from(v: JSXText) -> Self {
        JSXElementChild::JSXText(v)
    }
}

impl From<JSXExprContainer> for JSXElementChild {
    fn from(v: JSXExprContainer) -> Self {
        JSXElementChild::JSXExprContainer(v)
    }
}

impl From<JSXSpreadChild> for JSXElementChild {
    fn from(v: JSXSpreadChild) -> Self {
        JSXElementChild::JSXSpreadChild(v)
    }
}

impl From<Box<JSXElement>> for JSXElementChild {
    fn from(v: Box<JSXElement>) -> Self {
        JSXElementChild::JSXElement(v)
    }
}

impl From<JSXFragment> for JSXElementChild {
    fn from(v: JSXFragment) -> Self {
        JSXElementChild::JSXFragment(v)
    }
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

impl Take for JSXFragment {
    fn dummy() -> Self {
        JSXFragment {
            span: DUMMY_SP,
            opening: Take::dummy(),
            children: Take::dummy(),
            closing: Take::dummy(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct JSXOpeningFragment {
    pub span: Span,
}

impl crate::common::Spanned for JSXOpeningFragment {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for JSXOpeningFragment {
    fn dummy() -> Self {
        JSXOpeningFragment { span: DUMMY_SP }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Copy)]
pub struct JSXClosingFragment {
    pub span: Span,
}

impl crate::common::Spanned for JSXClosingFragment {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for JSXClosingFragment {
    fn dummy() -> Self {
        JSXClosingFragment { span: DUMMY_SP }
    }
}
