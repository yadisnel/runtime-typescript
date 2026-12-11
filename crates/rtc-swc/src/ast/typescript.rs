use crate::common::Span;

use crate::ast::{
    BigInt, BindingIdent, IdentName, TplElement,
    class::Decorator,
    expr::{Expr, ObjectLit},
    ident::Ident,
    lit::{Bool, Number, Str},
    module::ModuleItem,
    pat::{ArrayPat, AssignPat, ObjectPat, Pat, RestPat},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeAnn {
    pub span: Span,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsTypeAnn {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// TypeScript or Flow `this` parameter of a function.
///
/// This parameter describes the type of `this` inside the function and is not
/// emitted as a JavaScript runtime parameter.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsThisParam {
    pub span: Span,
    pub this_span: Span,
    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for TsThisParam {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeParamDecl {
    pub span: Span,
    pub params: Vec<TsTypeParam>,
}

impl crate::common::Spanned for TsTypeParamDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeParam {
    pub span: Span,
    pub name: Ident,

    pub is_in: bool,

    pub is_out: bool,

    pub is_const: bool,

    pub constraint: Option<Box<TsType>>,

    pub default: Option<Box<TsType>>,
}

impl crate::common::Spanned for TsTypeParam {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeParamInstantiation {
    pub span: Span,
    pub params: Vec<Box<TsType>>,
}

impl crate::common::Spanned for TsTypeParamInstantiation {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsParamProp {
    pub span: Span,
    pub decorators: Vec<Decorator>,
    /// At least one of `accessibility` or `readonly` must be set.
    pub accessibility: Option<Accessibility>,
    pub is_override: bool,
    pub readonly: bool,
    pub param: TsParamPropParam,
}

impl crate::common::Spanned for TsParamProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsParamPropParam {
    Ident(BindingIdent),

    Assign(AssignPat),
}

impl crate::common::Spanned for TsParamPropParam {
    fn span(&self) -> crate::common::Span {
        match self {
            TsParamPropParam::Ident(f0) => crate::common::Spanned::span(f0),
            TsParamPropParam::Assign(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<BindingIdent> for TsParamPropParam {
    fn from(v: BindingIdent) -> Self {
        TsParamPropParam::Ident(v)
    }
}

impl From<AssignPat> for TsParamPropParam {
    fn from(v: AssignPat) -> Self {
        TsParamPropParam::Assign(v)
    }
}

impl TsParamPropParam {
    pub fn as_ident(&self) -> Option<&BindingIdent> {
        match self {
            TsParamPropParam::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut BindingIdent> {
        match self {
            TsParamPropParam::Ident(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsQualifiedName {
    pub span: Span,
    pub left: TsEntityName,
    pub right: IdentName,
}

impl crate::common::Spanned for TsQualifiedName {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum TsEntityName {
    TsQualifiedName(Box<TsQualifiedName>),

    Ident(Ident),
}

impl crate::common::Spanned for TsEntityName {
    fn span(&self) -> crate::common::Span {
        match self {
            TsEntityName::TsQualifiedName(f0) => crate::common::Spanned::span(f0),
            TsEntityName::Ident(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Box<TsQualifiedName>> for TsEntityName {
    fn from(v: Box<TsQualifiedName>) -> Self {
        TsEntityName::TsQualifiedName(v)
    }
}

impl From<Ident> for TsEntityName {
    fn from(v: Ident) -> Self {
        TsEntityName::Ident(v)
    }
}

impl TsEntityName {
    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            TsEntityName::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            TsEntityName::Ident(v) => Some(v),
            _ => None,
        }
    }
}

// ================
// TypeScript type members (for type literal / interface / class)
// ================

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsTypeElement {
    TsCallSignatureDecl(TsCallSignatureDecl),

    TsConstructSignatureDecl(TsConstructSignatureDecl),

    TsPropertySignature(TsPropertySignature),

    TsGetterSignature(TsGetterSignature),

    TsSetterSignature(TsSetterSignature),

    TsMethodSignature(TsMethodSignature),

    TsIndexSignature(TsIndexSignature),
}

impl crate::common::Spanned for TsTypeElement {
    fn span(&self) -> crate::common::Span {
        match self {
            TsTypeElement::TsCallSignatureDecl(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsConstructSignatureDecl(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsPropertySignature(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsGetterSignature(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsSetterSignature(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsMethodSignature(f0) => crate::common::Spanned::span(f0),
            TsTypeElement::TsIndexSignature(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsCallSignatureDecl> for TsTypeElement {
    fn from(v: TsCallSignatureDecl) -> Self {
        TsTypeElement::TsCallSignatureDecl(v)
    }
}

impl From<TsConstructSignatureDecl> for TsTypeElement {
    fn from(v: TsConstructSignatureDecl) -> Self {
        TsTypeElement::TsConstructSignatureDecl(v)
    }
}

impl From<TsPropertySignature> for TsTypeElement {
    fn from(v: TsPropertySignature) -> Self {
        TsTypeElement::TsPropertySignature(v)
    }
}

impl From<TsGetterSignature> for TsTypeElement {
    fn from(v: TsGetterSignature) -> Self {
        TsTypeElement::TsGetterSignature(v)
    }
}

impl From<TsSetterSignature> for TsTypeElement {
    fn from(v: TsSetterSignature) -> Self {
        TsTypeElement::TsSetterSignature(v)
    }
}

impl From<TsMethodSignature> for TsTypeElement {
    fn from(v: TsMethodSignature) -> Self {
        TsTypeElement::TsMethodSignature(v)
    }
}

impl From<TsIndexSignature> for TsTypeElement {
    fn from(v: TsIndexSignature) -> Self {
        TsTypeElement::TsIndexSignature(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsCallSignatureDecl {
    pub span: Span,
    pub params: Vec<TsFnParam>,
    pub type_ann: Option<Box<TsTypeAnn>>,
    pub type_params: Option<Box<TsTypeParamDecl>>,
}

impl crate::common::Spanned for TsCallSignatureDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsConstructSignatureDecl {
    pub span: Span,
    pub params: Vec<TsFnParam>,
    pub type_ann: Option<Box<TsTypeAnn>>,
    pub type_params: Option<Box<TsTypeParamDecl>>,
}

impl crate::common::Spanned for TsConstructSignatureDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsPropertySignature {
    pub span: Span,
    pub readonly: bool,
    pub key: Box<Expr>,
    pub computed: bool,
    pub optional: bool,
    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for TsPropertySignature {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsGetterSignature {
    pub span: Span,
    pub key: Box<Expr>,
    pub computed: bool,
    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for TsGetterSignature {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsSetterSignature {
    pub span: Span,
    pub key: Box<Expr>,
    pub computed: bool,
    pub param: TsFnParam,
}

impl crate::common::Spanned for TsSetterSignature {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsMethodSignature {
    pub span: Span,
    pub key: Box<Expr>,
    pub computed: bool,
    pub optional: bool,
    pub params: Vec<TsFnParam>,
    pub type_ann: Option<Box<TsTypeAnn>>,
    pub type_params: Option<Box<TsTypeParamDecl>>,
}

impl crate::common::Spanned for TsMethodSignature {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsIndexSignature {
    pub params: Vec<TsFnParam>,
    pub type_ann: Option<Box<TsTypeAnn>>,

    pub readonly: bool,
    pub is_static: bool,
    pub span: Span,
}

impl crate::common::Spanned for TsIndexSignature {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

// ================
// TypeScript types
// ================

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum TsType {
    TsKeywordType(TsKeywordType),

    TsThisType(TsThisType),

    TsFnOrConstructorType(TsFnOrConstructorType),

    TsTypeRef(TsTypeRef),

    TsTypeQuery(TsTypeQuery),

    TsTypeLit(TsTypeLit),

    TsArrayType(TsArrayType),

    TsTupleType(TsTupleType),

    TsOptionalType(TsOptionalType),

    TsRestType(TsRestType),

    TsUnionOrIntersectionType(TsUnionOrIntersectionType),

    TsConditionalType(TsConditionalType),

    TsInferType(TsInferType),

    TsParenthesizedType(TsParenthesizedType),

    TsTypeOperator(TsTypeOperator),

    TsIndexedAccessType(TsIndexedAccessType),

    TsMappedType(TsMappedType),

    TsLitType(TsLitType),

    TsTypePredicate(TsTypePredicate),

    TsImportType(TsImportType),
}

impl crate::common::Spanned for TsType {
    fn span(&self) -> crate::common::Span {
        match self {
            TsType::TsKeywordType(f0) => crate::common::Spanned::span(f0),
            TsType::TsThisType(f0) => crate::common::Spanned::span(f0),
            TsType::TsFnOrConstructorType(f0) => crate::common::Spanned::span(f0),
            TsType::TsTypeRef(f0) => crate::common::Spanned::span(f0),
            TsType::TsTypeQuery(f0) => crate::common::Spanned::span(f0),
            TsType::TsTypeLit(f0) => crate::common::Spanned::span(f0),
            TsType::TsArrayType(f0) => crate::common::Spanned::span(f0),
            TsType::TsTupleType(f0) => crate::common::Spanned::span(f0),
            TsType::TsOptionalType(f0) => crate::common::Spanned::span(f0),
            TsType::TsRestType(f0) => crate::common::Spanned::span(f0),
            TsType::TsUnionOrIntersectionType(f0) => crate::common::Spanned::span(f0),
            TsType::TsConditionalType(f0) => crate::common::Spanned::span(f0),
            TsType::TsInferType(f0) => crate::common::Spanned::span(f0),
            TsType::TsParenthesizedType(f0) => crate::common::Spanned::span(f0),
            TsType::TsTypeOperator(f0) => crate::common::Spanned::span(f0),
            TsType::TsIndexedAccessType(f0) => crate::common::Spanned::span(f0),
            TsType::TsMappedType(f0) => crate::common::Spanned::span(f0),
            TsType::TsLitType(f0) => crate::common::Spanned::span(f0),
            TsType::TsTypePredicate(f0) => crate::common::Spanned::span(f0),
            TsType::TsImportType(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsKeywordType> for TsType {
    fn from(v: TsKeywordType) -> Self {
        TsType::TsKeywordType(v)
    }
}

impl From<TsThisType> for TsType {
    fn from(v: TsThisType) -> Self {
        TsType::TsThisType(v)
    }
}

impl From<TsFnOrConstructorType> for TsType {
    fn from(v: TsFnOrConstructorType) -> Self {
        TsType::TsFnOrConstructorType(v)
    }
}

impl From<TsTypeRef> for TsType {
    fn from(v: TsTypeRef) -> Self {
        TsType::TsTypeRef(v)
    }
}

impl From<TsTypeQuery> for TsType {
    fn from(v: TsTypeQuery) -> Self {
        TsType::TsTypeQuery(v)
    }
}

impl From<TsTypeLit> for TsType {
    fn from(v: TsTypeLit) -> Self {
        TsType::TsTypeLit(v)
    }
}

impl From<TsArrayType> for TsType {
    fn from(v: TsArrayType) -> Self {
        TsType::TsArrayType(v)
    }
}

impl From<TsTupleType> for TsType {
    fn from(v: TsTupleType) -> Self {
        TsType::TsTupleType(v)
    }
}

impl From<TsOptionalType> for TsType {
    fn from(v: TsOptionalType) -> Self {
        TsType::TsOptionalType(v)
    }
}

impl From<TsRestType> for TsType {
    fn from(v: TsRestType) -> Self {
        TsType::TsRestType(v)
    }
}

impl From<TsUnionOrIntersectionType> for TsType {
    fn from(v: TsUnionOrIntersectionType) -> Self {
        TsType::TsUnionOrIntersectionType(v)
    }
}

impl From<TsConditionalType> for TsType {
    fn from(v: TsConditionalType) -> Self {
        TsType::TsConditionalType(v)
    }
}

impl From<TsInferType> for TsType {
    fn from(v: TsInferType) -> Self {
        TsType::TsInferType(v)
    }
}

impl From<TsParenthesizedType> for TsType {
    fn from(v: TsParenthesizedType) -> Self {
        TsType::TsParenthesizedType(v)
    }
}

impl From<TsTypeOperator> for TsType {
    fn from(v: TsTypeOperator) -> Self {
        TsType::TsTypeOperator(v)
    }
}

impl From<TsIndexedAccessType> for TsType {
    fn from(v: TsIndexedAccessType) -> Self {
        TsType::TsIndexedAccessType(v)
    }
}

impl From<TsMappedType> for TsType {
    fn from(v: TsMappedType) -> Self {
        TsType::TsMappedType(v)
    }
}

impl From<TsLitType> for TsType {
    fn from(v: TsLitType) -> Self {
        TsType::TsLitType(v)
    }
}

impl From<TsTypePredicate> for TsType {
    fn from(v: TsTypePredicate) -> Self {
        TsType::TsTypePredicate(v)
    }
}

impl From<TsImportType> for TsType {
    fn from(v: TsImportType) -> Self {
        TsType::TsImportType(v)
    }
}

// Implement Clone without inline to avoid multiple copies of the
// implementation.
impl Clone for TsType {
    fn clone(&self) -> Self {
        use TsType::*;
        match self {
            TsKeywordType(t) => TsKeywordType(t.clone()),
            TsThisType(t) => TsThisType(*t),
            TsFnOrConstructorType(t) => TsFnOrConstructorType(t.clone()),
            TsTypeRef(t) => TsTypeRef(t.clone()),
            TsTypeQuery(t) => TsTypeQuery(t.clone()),
            TsTypeLit(t) => TsTypeLit(t.clone()),
            TsArrayType(t) => TsArrayType(t.clone()),
            TsTupleType(t) => TsTupleType(t.clone()),
            TsOptionalType(t) => TsOptionalType(t.clone()),
            TsRestType(t) => TsRestType(t.clone()),
            TsUnionOrIntersectionType(t) => TsUnionOrIntersectionType(t.clone()),
            TsConditionalType(t) => TsConditionalType(t.clone()),
            TsInferType(t) => TsInferType(t.clone()),
            TsParenthesizedType(t) => TsParenthesizedType(t.clone()),
            TsTypeOperator(t) => TsTypeOperator(t.clone()),
            TsIndexedAccessType(t) => TsIndexedAccessType(t.clone()),
            TsMappedType(t) => TsMappedType(t.clone()),
            TsLitType(t) => TsLitType(t.clone()),
            TsTypePredicate(t) => TsTypePredicate(t.clone()),
            TsImportType(t) => TsImportType(t.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsFnOrConstructorType {
    TsFnType(TsFnType),

    TsConstructorType(TsConstructorType),
}

impl crate::common::Spanned for TsFnOrConstructorType {
    fn span(&self) -> crate::common::Span {
        match self {
            TsFnOrConstructorType::TsFnType(f0) => crate::common::Spanned::span(f0),
            TsFnOrConstructorType::TsConstructorType(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsFnType> for TsFnOrConstructorType {
    fn from(v: TsFnType) -> Self {
        TsFnOrConstructorType::TsFnType(v)
    }
}

impl From<TsConstructorType> for TsFnOrConstructorType {
    fn from(v: TsConstructorType) -> Self {
        TsFnOrConstructorType::TsConstructorType(v)
    }
}

impl From<TsFnType> for TsType {
    fn from(t: TsFnType) -> Self {
        TsFnOrConstructorType::TsFnType(t).into()
    }
}

impl From<TsConstructorType> for TsType {
    fn from(t: TsConstructorType) -> Self {
        TsFnOrConstructorType::TsConstructorType(t).into()
    }
}

impl From<TsUnionType> for TsType {
    fn from(t: TsUnionType) -> Self {
        TsUnionOrIntersectionType::TsUnionType(t).into()
    }
}

impl From<TsIntersectionType> for TsType {
    fn from(t: TsIntersectionType) -> Self {
        TsUnionOrIntersectionType::TsIntersectionType(t).into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsKeywordType {
    pub span: Span,
    pub kind: TsKeywordTypeKind,
}

impl crate::common::Spanned for TsKeywordType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum TsKeywordTypeKind {
    TsAnyKeyword,

    TsUnknownKeyword,

    TsNumberKeyword,

    TsObjectKeyword,

    TsBooleanKeyword,

    TsBigIntKeyword,

    TsStringKeyword,

    TsSymbolKeyword,

    TsVoidKeyword,

    TsUndefinedKeyword,

    TsNullKeyword,

    TsNeverKeyword,

    TsIntrinsicKeyword,
}

#[derive(Clone, Debug, PartialEq, Copy, Eq, Hash)]
pub struct TsThisType {
    pub span: Span,
}

impl crate::common::Spanned for TsThisType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsFnParam {
    Ident(BindingIdent),

    Array(ArrayPat),

    Rest(RestPat),

    Object(ObjectPat),
}

impl crate::common::Spanned for TsFnParam {
    fn span(&self) -> crate::common::Span {
        match self {
            TsFnParam::Ident(f0) => crate::common::Spanned::span(f0),
            TsFnParam::Array(f0) => crate::common::Spanned::span(f0),
            TsFnParam::Rest(f0) => crate::common::Spanned::span(f0),
            TsFnParam::Object(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<BindingIdent> for TsFnParam {
    fn from(v: BindingIdent) -> Self {
        TsFnParam::Ident(v)
    }
}

impl From<ArrayPat> for TsFnParam {
    fn from(v: ArrayPat) -> Self {
        TsFnParam::Array(v)
    }
}

impl From<RestPat> for TsFnParam {
    fn from(v: RestPat) -> Self {
        TsFnParam::Rest(v)
    }
}

impl From<ObjectPat> for TsFnParam {
    fn from(v: ObjectPat) -> Self {
        TsFnParam::Object(v)
    }
}

impl TsFnParam {
    pub fn as_ident(&self) -> Option<&BindingIdent> {
        match self {
            TsFnParam::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut BindingIdent> {
        match self {
            TsFnParam::Ident(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsFnType {
    pub span: Span,
    pub params: Vec<TsFnParam>,

    pub type_params: Option<Box<TsTypeParamDecl>>,
    pub type_ann: Box<TsTypeAnn>,
}

impl crate::common::Spanned for TsFnType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsConstructorType {
    pub span: Span,
    pub params: Vec<TsFnParam>,
    pub type_params: Option<Box<TsTypeParamDecl>>,
    pub type_ann: Box<TsTypeAnn>,
    pub is_abstract: bool,
}

impl crate::common::Spanned for TsConstructorType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeRef {
    pub span: Span,
    pub type_name: TsEntityName,
    pub type_params: Option<Box<TsTypeParamInstantiation>>,
}

impl crate::common::Spanned for TsTypeRef {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypePredicate {
    pub span: Span,
    pub asserts: bool,
    pub param_name: TsThisTypeOrIdent,
    pub type_ann: Option<Box<TsTypeAnn>>,
}

impl crate::common::Spanned for TsTypePredicate {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[allow(variant_size_differences)]
pub enum TsThisTypeOrIdent {
    TsThisType(TsThisType),

    Ident(Ident),
}

impl crate::common::Spanned for TsThisTypeOrIdent {
    fn span(&self) -> crate::common::Span {
        match self {
            TsThisTypeOrIdent::TsThisType(f0) => crate::common::Spanned::span(f0),
            TsThisTypeOrIdent::Ident(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsThisType> for TsThisTypeOrIdent {
    fn from(v: TsThisType) -> Self {
        TsThisTypeOrIdent::TsThisType(v)
    }
}

impl From<Ident> for TsThisTypeOrIdent {
    fn from(v: Ident) -> Self {
        TsThisTypeOrIdent::Ident(v)
    }
}

impl TsThisTypeOrIdent {
    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            TsThisTypeOrIdent::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            TsThisTypeOrIdent::Ident(v) => Some(v),
            _ => None,
        }
    }
}

/// `typeof` operator
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeQuery {
    pub span: Span,
    pub expr_name: TsTypeQueryExpr,
    pub type_args: Option<Box<TsTypeParamInstantiation>>,
}

impl crate::common::Spanned for TsTypeQuery {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsTypeQueryExpr {
    TsEntityName(TsEntityName),

    Import(TsImportType),
}

impl crate::common::Spanned for TsTypeQueryExpr {
    fn span(&self) -> crate::common::Span {
        match self {
            TsTypeQueryExpr::TsEntityName(f0) => crate::common::Spanned::span(f0),
            TsTypeQueryExpr::Import(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsEntityName> for TsTypeQueryExpr {
    fn from(v: TsEntityName) -> Self {
        TsTypeQueryExpr::TsEntityName(v)
    }
}

impl From<TsImportType> for TsTypeQueryExpr {
    fn from(v: TsImportType) -> Self {
        TsTypeQueryExpr::Import(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsImportCallOptions {
    pub span: Span,
    pub with: Box<ObjectLit>,
}

impl crate::common::Spanned for TsImportCallOptions {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsImportType {
    pub span: Span,
    pub arg: Str,
    pub qualifier: Option<TsEntityName>,
    pub type_args: Option<Box<TsTypeParamInstantiation>>,
    pub attributes: Option<TsImportCallOptions>,
}

impl crate::common::Spanned for TsImportType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeLit {
    pub span: Span,
    pub members: Vec<TsTypeElement>,
}

impl crate::common::Spanned for TsTypeLit {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsArrayType {
    pub span: Span,
    pub elem_type: Box<TsType>,
}

impl crate::common::Spanned for TsArrayType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTupleType {
    pub span: Span,
    pub elem_types: Vec<TsTupleElement>,
}

impl crate::common::Spanned for TsTupleType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTupleElement {
    pub span: Span,
    /// `Ident` or `RestPat { arg: Ident }`
    pub label: Option<Pat>,
    pub ty: Box<TsType>,
}

impl crate::common::Spanned for TsTupleElement {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsOptionalType {
    pub span: Span,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsOptionalType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsRestType {
    pub span: Span,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsRestType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsUnionOrIntersectionType {
    TsUnionType(TsUnionType),

    TsIntersectionType(TsIntersectionType),
}

impl crate::common::Spanned for TsUnionOrIntersectionType {
    fn span(&self) -> crate::common::Span {
        match self {
            TsUnionOrIntersectionType::TsUnionType(f0) => crate::common::Spanned::span(f0),
            TsUnionOrIntersectionType::TsIntersectionType(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsUnionType> for TsUnionOrIntersectionType {
    fn from(v: TsUnionType) -> Self {
        TsUnionOrIntersectionType::TsUnionType(v)
    }
}

impl From<TsIntersectionType> for TsUnionOrIntersectionType {
    fn from(v: TsIntersectionType) -> Self {
        TsUnionOrIntersectionType::TsIntersectionType(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsUnionType {
    pub span: Span,
    pub types: Vec<Box<TsType>>,
}

impl crate::common::Spanned for TsUnionType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsIntersectionType {
    pub span: Span,
    pub types: Vec<Box<TsType>>,
}

impl crate::common::Spanned for TsIntersectionType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsConditionalType {
    pub span: Span,
    pub check_type: Box<TsType>,
    pub extends_type: Box<TsType>,
    pub true_type: Box<TsType>,
    pub false_type: Box<TsType>,
}

impl crate::common::Spanned for TsConditionalType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsInferType {
    pub span: Span,
    pub type_param: TsTypeParam,
}

impl crate::common::Spanned for TsInferType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsParenthesizedType {
    pub span: Span,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsParenthesizedType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeOperator {
    pub span: Span,
    pub op: TsTypeOperatorOp,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsTypeOperator {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum TsTypeOperatorOp {
    /// `keyof`
    KeyOf,
    /// `unique`
    Unique,
    /// `readonly`
    ReadOnly,
}

impl TsTypeOperatorOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            TsTypeOperatorOp::KeyOf => "keyof",
            TsTypeOperatorOp::Unique => "unique",
            TsTypeOperatorOp::ReadOnly => "readonly",
        }
    }
}

impl std::str::FromStr for TsTypeOperatorOp {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "keyof" => Ok(TsTypeOperatorOp::KeyOf),
            "unique" => Ok(TsTypeOperatorOp::Unique),
            "readonly" => Ok(TsTypeOperatorOp::ReadOnly),
            _ => Err(()),
        }
    }
}

impl std::fmt::Debug for TsTypeOperatorOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl std::fmt::Display for TsTypeOperatorOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.as_str(), f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsIndexedAccessType {
    pub span: Span,
    pub readonly: bool,
    pub obj_type: Box<TsType>,
    pub index_type: Box<TsType>,
}

impl crate::common::Spanned for TsIndexedAccessType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TruePlusMinus {
    True,
    Plus,
    Minus,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsMappedType {
    pub span: Span,
    pub readonly: Option<TruePlusMinus>,
    pub type_param: TsTypeParam,
    pub name_type: Option<Box<TsType>>,
    pub optional: Option<TruePlusMinus>,
    pub type_ann: Option<Box<TsType>>,
}

impl crate::common::Spanned for TsMappedType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsLitType {
    pub span: Span,
    pub lit: TsLit,
}

impl crate::common::Spanned for TsLitType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsLit {
    Number(Number),

    Str(Str),

    Bool(Bool),

    BigInt(BigInt),

    Tpl(TsTplLitType),
}

impl crate::common::Spanned for TsLit {
    fn span(&self) -> crate::common::Span {
        match self {
            TsLit::Number(f0) => crate::common::Spanned::span(f0),
            TsLit::Str(f0) => crate::common::Spanned::span(f0),
            TsLit::Bool(f0) => crate::common::Spanned::span(f0),
            TsLit::BigInt(f0) => crate::common::Spanned::span(f0),
            TsLit::Tpl(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Number> for TsLit {
    fn from(v: Number) -> Self {
        TsLit::Number(v)
    }
}

impl From<Str> for TsLit {
    fn from(v: Str) -> Self {
        TsLit::Str(v)
    }
}

impl From<Bool> for TsLit {
    fn from(v: Bool) -> Self {
        TsLit::Bool(v)
    }
}

impl From<BigInt> for TsLit {
    fn from(v: BigInt) -> Self {
        TsLit::BigInt(v)
    }
}

impl From<TsTplLitType> for TsLit {
    fn from(v: TsTplLitType) -> Self {
        TsLit::Tpl(v)
    }
}

impl TsLit {
    pub fn is_str(&self) -> bool {
        matches!(self, TsLit::Str(..))
    }

    pub fn as_str(&self) -> Option<&Str> {
        match self {
            TsLit::Str(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTplLitType {
    pub span: Span,

    pub types: Vec<Box<TsType>>,

    pub quasis: Vec<TplElement>,
}

impl crate::common::Spanned for TsTplLitType {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

// // ================
// // TypeScript declarations
// // ================

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsInterfaceDecl {
    pub span: Span,
    pub id: Ident,
    pub declare: bool,
    pub type_params: Option<Box<TsTypeParamDecl>>,
    pub extends: Vec<TsExprWithTypeArgs>,
    pub body: TsInterfaceBody,
}

impl crate::common::Spanned for TsInterfaceDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsInterfaceBody {
    pub span: Span,
    pub body: Vec<TsTypeElement>,
}

impl crate::common::Spanned for TsInterfaceBody {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsExprWithTypeArgs {
    pub span: Span,
    pub expr: Box<Expr>,
    pub type_args: Option<Box<TsTypeParamInstantiation>>,
}

impl crate::common::Spanned for TsExprWithTypeArgs {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeAliasDecl {
    pub span: Span,
    pub declare: bool,
    pub id: Ident,
    pub type_params: Option<Box<TsTypeParamDecl>>,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsTypeAliasDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsEnumDecl {
    pub span: Span,
    pub declare: bool,
    pub is_const: bool,
    pub id: Ident,
    pub members: Vec<TsEnumMember>,
}

impl crate::common::Spanned for TsEnumDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsEnumMember {
    pub span: Span,
    pub id: TsEnumMemberId,
    pub init: Option<Box<Expr>>,
}

impl crate::common::Spanned for TsEnumMember {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

///
/// - Invalid: [Ident] with empty symbol.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsEnumMemberId {
    Ident(Ident),

    Str(Str),
}

impl crate::common::Spanned for TsEnumMemberId {
    fn span(&self) -> crate::common::Span {
        match self {
            TsEnumMemberId::Ident(f0) => crate::common::Spanned::span(f0),
            TsEnumMemberId::Str(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Ident> for TsEnumMemberId {
    fn from(v: Ident) -> Self {
        TsEnumMemberId::Ident(v)
    }
}

impl From<Str> for TsEnumMemberId {
    fn from(v: Str) -> Self {
        TsEnumMemberId::Str(v)
    }
}

impl TsEnumMemberId {
    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            TsEnumMemberId::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            TsEnumMemberId::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_str(&self) -> bool {
        matches!(self, TsEnumMemberId::Str(..))
    }

    pub fn as_str(&self) -> Option<&Str> {
        match self {
            TsEnumMemberId::Str(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsModuleDecl {
    pub span: Span,
    pub declare: bool,
    /// In TypeScript, this is only available through`node.flags`.
    pub global: bool,
    pub namespace: bool,

    pub id: TsModuleName,
    pub body: Option<TsNamespaceBody>,
}

impl crate::common::Spanned for TsModuleDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// `namespace A.B { }` is a namespace named `A` with another TsNamespaceDecl as
/// its body.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsNamespaceBody {
    TsModuleBlock(TsModuleBlock),

    TsNamespaceDecl(TsNamespaceDecl),
}

impl crate::common::Spanned for TsNamespaceBody {
    fn span(&self) -> crate::common::Span {
        match self {
            TsNamespaceBody::TsModuleBlock(f0) => crate::common::Spanned::span(f0),
            TsNamespaceBody::TsNamespaceDecl(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsModuleBlock> for TsNamespaceBody {
    fn from(v: TsModuleBlock) -> Self {
        TsNamespaceBody::TsModuleBlock(v)
    }
}

impl From<TsNamespaceDecl> for TsNamespaceBody {
    fn from(v: TsNamespaceDecl) -> Self {
        TsNamespaceBody::TsNamespaceDecl(v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsModuleBlock {
    pub span: Span,
    pub body: Vec<ModuleItem>,
}

impl crate::common::Spanned for TsModuleBlock {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsNamespaceDecl {
    pub span: Span,
    pub declare: bool,
    /// In TypeScript, this is only available through`node.flags`.
    pub global: bool,
    pub id: Ident,
    pub body: Box<TsNamespaceBody>,
}

impl crate::common::Spanned for TsNamespaceDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsModuleName {
    Ident(Ident),

    Str(Str),
}

impl crate::common::Spanned for TsModuleName {
    fn span(&self) -> crate::common::Span {
        match self {
            TsModuleName::Ident(f0) => crate::common::Spanned::span(f0),
            TsModuleName::Str(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Ident> for TsModuleName {
    fn from(v: Ident) -> Self {
        TsModuleName::Ident(v)
    }
}

impl From<Str> for TsModuleName {
    fn from(v: Str) -> Self {
        TsModuleName::Str(v)
    }
}

impl TsModuleName {
    pub fn as_ident(&self) -> Option<&Ident> {
        match self {
            TsModuleName::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut Ident> {
        match self {
            TsModuleName::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_str(&self) -> bool {
        matches!(self, TsModuleName::Str(..))
    }

    pub fn as_str(&self) -> Option<&Str> {
        match self {
            TsModuleName::Str(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsImportEqualsDecl {
    pub span: Span,
    pub is_export: bool,
    pub is_type_only: bool,
    pub id: Ident,
    pub module_ref: TsModuleRef,
}

impl crate::common::Spanned for TsImportEqualsDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TsModuleRef {
    TsEntityName(TsEntityName),

    TsExternalModuleRef(TsExternalModuleRef),
}

impl crate::common::Spanned for TsModuleRef {
    fn span(&self) -> crate::common::Span {
        match self {
            TsModuleRef::TsEntityName(f0) => crate::common::Spanned::span(f0),
            TsModuleRef::TsExternalModuleRef(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<TsEntityName> for TsModuleRef {
    fn from(v: TsEntityName) -> Self {
        TsModuleRef::TsEntityName(v)
    }
}

impl From<TsExternalModuleRef> for TsModuleRef {
    fn from(v: TsExternalModuleRef) -> Self {
        TsModuleRef::TsExternalModuleRef(v)
    }
}

impl TsModuleRef {
    pub fn is_ts_external_module_ref(&self) -> bool {
        matches!(self, TsModuleRef::TsExternalModuleRef(..))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsExternalModuleRef {
    pub span: Span,
    pub expr: Str,
}

impl crate::common::Spanned for TsExternalModuleRef {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

/// TypeScript's own parser uses ExportAssignment for both `export default` and
/// `export =`. But for @babel/parser, `export default` is an ExportDefaultDecl,
/// so a TsExportAssignment is always `export =`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsExportAssignment {
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for TsExportAssignment {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsNamespaceExportDecl {
    pub span: Span,
    pub id: Ident,
}

impl crate::common::Spanned for TsNamespaceExportDecl {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

// // ================
// // TypeScript exprs
// // ================

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsAsExpr {
    pub span: Span,
    pub expr: Box<Expr>,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsAsExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsTypeAssertion {
    pub span: Span,
    pub expr: Box<Expr>,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsTypeAssertion {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsNonNullExpr {
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for TsNonNullExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsSatisfiesExpr {
    pub span: Span,
    pub expr: Box<Expr>,
    pub type_ann: Box<TsType>,
}

impl crate::common::Spanned for TsSatisfiesExpr {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Accessibility {
    Public,
    Protected,
    Private,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsConstAssertion {
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for TsConstAssertion {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TsInstantiation {
    pub span: Span,
    pub expr: Box<Expr>,
    pub type_args: Box<TsTypeParamInstantiation>,
}

impl crate::common::Spanned for TsInstantiation {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
