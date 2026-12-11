use crate::common::{DUMMY_SP, Span, util::take::Take};

use crate::ast::{
    Id, IdentName, MemberProp,
    expr::Expr,
    function::Function,
    ident::Ident,
    lit::{BigInt, Number, Str},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Prop {
    /// `a` in `{ a, }`
    Shorthand(Ident),

    /// `key: value` in `{ key: value, }`
    KeyValue(KeyValueProp),

    /// This is **invalid** for object literal.
    Assign(AssignProp),

    Getter(GetterProp),

    Setter(SetterProp),

    Method(MethodProp),
}

impl crate::common::Spanned for Prop {
    fn span(&self) -> crate::common::Span {
        match self {
            Prop::Shorthand(f0) => crate::common::Spanned::span(f0),
            Prop::KeyValue(f0) => crate::common::Spanned::span(f0),
            Prop::Assign(f0) => crate::common::Spanned::span(f0),
            Prop::Getter(f0) => crate::common::Spanned::span(f0),
            Prop::Setter(f0) => crate::common::Spanned::span(f0),
            Prop::Method(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<Ident> for Prop {
    fn from(v: Ident) -> Self {
        Prop::Shorthand(v)
    }
}

impl From<KeyValueProp> for Prop {
    fn from(v: KeyValueProp) -> Self {
        Prop::KeyValue(v)
    }
}

impl From<AssignProp> for Prop {
    fn from(v: AssignProp) -> Self {
        Prop::Assign(v)
    }
}

impl From<GetterProp> for Prop {
    fn from(v: GetterProp) -> Self {
        Prop::Getter(v)
    }
}

impl From<SetterProp> for Prop {
    fn from(v: SetterProp) -> Self {
        Prop::Setter(v)
    }
}

impl From<MethodProp> for Prop {
    fn from(v: MethodProp) -> Self {
        Prop::Method(v)
    }
}

bridge_from!(Prop, Ident, IdentName);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyValueProp {
    pub key: PropName,

    pub value: Box<Expr>,
}

impl crate::common::Spanned for KeyValueProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.key)
            .with_hi(crate::common::Spanned::span(&self.value).hi())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AssignProp {
    pub span: Span,
    pub key: Ident,
    pub value: Box<Expr>,
}

impl crate::common::Spanned for AssignProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct GetterProp {
    pub span: Span,
    pub key: PropName,
    /// Function backing the getter.
    pub function: Box<Function>,
}

impl crate::common::Spanned for GetterProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct SetterProp {
    pub span: Span,
    pub key: PropName,
    /// Function backing the setter.
    pub function: Box<Function>,
}

impl crate::common::Spanned for SetterProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MethodProp {
    pub key: PropName,

    pub function: Box<Function>,
}

impl crate::common::Spanned for MethodProp {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.function)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PropName {
    Ident(IdentName),
    /// String literal.
    Str(Str),
    /// Numeric literal.
    Num(Number),

    Computed(ComputedPropName),

    BigInt(BigInt),
}

impl crate::common::Spanned for PropName {
    fn span(&self) -> crate::common::Span {
        match self {
            PropName::Ident(f0) => crate::common::Spanned::span(f0),
            PropName::Str(f0) => crate::common::Spanned::span(f0),
            PropName::Num(f0) => crate::common::Spanned::span(f0),
            PropName::Computed(f0) => crate::common::Spanned::span(f0),
            PropName::BigInt(f0) => crate::common::Spanned::span(f0),
        }
    }
}

impl From<IdentName> for PropName {
    fn from(v: IdentName) -> Self {
        PropName::Ident(v)
    }
}

impl From<Str> for PropName {
    fn from(v: Str) -> Self {
        PropName::Str(v)
    }
}

impl From<Number> for PropName {
    fn from(v: Number) -> Self {
        PropName::Num(v)
    }
}

impl From<ComputedPropName> for PropName {
    fn from(v: ComputedPropName) -> Self {
        PropName::Computed(v)
    }
}

impl From<BigInt> for PropName {
    fn from(v: BigInt) -> Self {
        PropName::BigInt(v)
    }
}

impl PropName {
    pub fn as_ident(&self) -> Option<&IdentName> {
        match self {
            PropName::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_mut_ident(&mut self) -> Option<&mut IdentName> {
        match self {
            PropName::Ident(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_str(&self) -> bool {
        matches!(self, PropName::Str(..))
    }

    pub fn as_str(&self) -> Option<&Str> {
        match self {
            PropName::Str(v) => Some(v),
            _ => None,
        }
    }
}

bridge_from!(PropName, IdentName, Ident);
bridge_from!(PropName, Ident, Id);

impl Default for PropName {
    fn default() -> Self {
        PropName::Ident(Default::default())
    }
}

impl Take for PropName {
    fn dummy() -> Self {
        PropName::Ident(Take::dummy())
    }
}

impl From<PropName> for MemberProp {
    fn from(p: PropName) -> Self {
        match p {
            PropName::Ident(p) => MemberProp::Ident(p),
            PropName::Computed(p) => MemberProp::Computed(p),
            PropName::Str(p) => MemberProp::Computed(ComputedPropName {
                span: DUMMY_SP,
                expr: p.into(),
            }),
            PropName::Num(p) => MemberProp::Computed(ComputedPropName {
                span: DUMMY_SP,
                expr: p.into(),
            }),
            PropName::BigInt(p) => MemberProp::Computed(ComputedPropName {
                span: DUMMY_SP,
                expr: p.into(),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ComputedPropName {
    /// Span including `[` and `]`.
    pub span: Span,
    pub expr: Box<Expr>,
}

impl crate::common::Spanned for ComputedPropName {
    fn span(&self) -> crate::common::Span {
        crate::common::Spanned::span(&self.span)
    }
}

impl Take for ComputedPropName {
    fn dummy() -> Self {
        Self {
            span: DUMMY_SP,
            expr: Take::dummy(),
        }
    }
}
