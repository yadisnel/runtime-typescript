//! The members of a class that take decorators, seen alike.

use rtc_swc::ast::{ClassMember, Decorator, Expr, Function, Key, MethodKind, PropName, TsTypeAnn};
use rtc_swc::common::{Span, Spanned};

/// What a member with decorators is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Method,
    Getter,
    Setter,
    Accessor,
    Field,
}

impl Kind {
    /// Its name in the context of a decorator.
    pub fn name(self) -> &'static str {
        match self {
            Self::Method => "method",
            Self::Getter => "getter",
            Self::Setter => "setter",
            Self::Accessor => "accessor",
            Self::Field => "field",
        }
    }
}

/// The key of a member.
#[derive(Clone, Copy)]
pub(super) enum MemberKey<'a> {
    Public(&'a PropName),
    Private(&'a str),
}

/// A member with decorators.
#[derive(Clone, Copy)]
pub(super) struct Member<'a> {
    pub span: Span,
    pub key: MemberKey<'a>,
    pub key_span: Span,
    pub kind: Kind,
    pub is_static: bool,
    pub is_readonly: bool,
    pub decorators: &'a [Decorator],
    /// The code of a method, a getter or a setter.
    pub function: Option<&'a Function>,
    /// The initial value of a field or an accessor.
    pub value: Option<&'a Expr>,
    /// The type a field or an accessor is written with.
    pub annotation: Option<&'a TsTypeAnn>,
}

/// The decorators of a member of a class.
pub(super) fn decorators(member: &ClassMember) -> &[Decorator] {
    match member {
        ClassMember::Method(method) => &method.function.decorators,
        ClassMember::PrivateMethod(method) => &method.function.decorators,
        ClassMember::ClassProp(prop) => &prop.decorators,
        ClassMember::PrivateProp(prop) => &prop.decorators,
        ClassMember::AutoAccessor(accessor) => &accessor.decorators,
        _ => &[],
    }
}

fn of_method(kind: MethodKind) -> Kind {
    match kind {
        MethodKind::Method => Kind::Method,
        MethodKind::Getter => Kind::Getter,
        MethodKind::Setter => Kind::Setter,
    }
}

impl<'a> Member<'a> {
    /// Its name, as the stack of an error shows it; `text` is its key in the source.
    pub fn shown(&self, text: &str) -> String {
        match self.key {
            MemberKey::Public(PropName::Str(key)) => key.value.to_string_lossy().into_owned(),
            _ => text.to_owned(),
        }
    }

    /// `member`, when it has decorators.
    pub fn of(member: &'a ClassMember) -> Option<Self> {
        let decorators = decorators(member);
        if decorators.is_empty() {
            return None;
        }
        let of = |key: MemberKey<'a>, key_span: Span, kind: Kind, is_static: bool| Self {
            span: member.span(),
            key,
            key_span,
            kind,
            is_static,
            is_readonly: false,
            decorators,
            function: None,
            value: None,
            annotation: None,
        };
        Some(match member {
            ClassMember::Method(m) => Self {
                function: Some(&m.function),
                ..of(MemberKey::Public(&m.key), m.key.span(), of_method(m.kind), m.is_static)
            },
            ClassMember::PrivateMethod(m) => Self {
                function: Some(&m.function),
                ..of(MemberKey::Private(&m.key.name), m.key.span, of_method(m.kind), m.is_static)
            },
            ClassMember::ClassProp(p) => Self {
                value: p.value.as_deref(),
                annotation: p.type_ann.as_deref(),
                is_readonly: p.readonly,
                ..of(MemberKey::Public(&p.key), p.key.span(), Kind::Field, p.is_static)
            },
            ClassMember::PrivateProp(p) => Self {
                value: p.value.as_deref(),
                annotation: p.type_ann.as_deref(),
                is_readonly: p.readonly,
                ..of(MemberKey::Private(&p.key.name), p.key.span, Kind::Field, p.is_static)
            },
            ClassMember::AutoAccessor(a) => {
                let (key, span) = match &a.key {
                    Key::Public(key) => (MemberKey::Public(key), key.span()),
                    Key::Private(key) => (MemberKey::Private(&key.name), key.span),
                };
                Self {
                    value: a.value.as_deref(),
                    annotation: a.type_ann.as_deref(),
                    ..of(key, span, Kind::Accessor, a.is_static)
                }
            }
            _ => return None,
        })
    }
}
