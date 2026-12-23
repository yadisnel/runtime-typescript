//! The members of declarations that merge, a class with the interfaces of its name or several interfaces, held against
//! each other: a name is a method in all or a property in all (TS2300), and a property has the same modifiers (TS2687).

use rtc_swc::ast::{Accessibility, Class, ClassMember, Expr, Lit, MethodKind, TsInterfaceDecl, TsTypeElement};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;

/// A member as its declaration writes it.
struct Member {
    name: String,
    at: Span,
    /// None for a method.
    modifiers: Option<Modifiers>,
}

/// What the declarations of one property must agree on.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Modifiers {
    access: Accessibility,
    is_readonly: bool,
    is_optional: bool,
}

fn key_name(key: &Expr, computed: bool) -> Option<String> {
    match key {
        Expr::Ident(ident) if !computed => Some(ident.sym.to_string()),
        Expr::Lit(Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn interface_members(interface: &TsInterfaceDecl) -> Vec<Member> {
    let member = |member: &TsTypeElement| match member {
        TsTypeElement::TsPropertySignature(own) => Some(Member {
            name: key_name(&own.key, own.computed)?,
            at: own.key.span(),
            modifiers: Some(Modifiers {
                access: Accessibility::Public,
                is_readonly: own.readonly,
                is_optional: own.optional,
            }),
        }),
        TsTypeElement::TsMethodSignature(own) => {
            Some(Member { name: key_name(&own.key, own.computed)?, at: own.key.span(), modifiers: None })
        }
        _ => None,
    };
    interface.body.body.iter().filter_map(member).collect()
}

fn class_members(class: &Class) -> Vec<Member> {
    let member = |member: &ClassMember| match member {
        ClassMember::ClassProp(own) if !own.is_static => Some(Member {
            name: crate::classes::prop_name(&own.key)?,
            at: own.key.span(),
            modifiers: Some(Modifiers {
                access: own.accessibility.unwrap_or(Accessibility::Public),
                is_readonly: own.readonly,
                is_optional: own.is_optional,
            }),
        }),
        ClassMember::Method(own) if !own.is_static && own.kind == MethodKind::Method => {
            Some(Member { name: crate::classes::prop_name(&own.key)?, at: own.key.span(), modifiers: None })
        }
        _ => None,
    };
    class.body.iter().filter_map(member).collect()
}

/// The name of the property of its instances that a class member declares.
pub(crate) fn property_name(member: &ClassMember) -> Option<String> {
    match member {
        ClassMember::ClassProp(own) if !own.is_static => crate::classes::prop_name(&own.key),
        _ => None,
    }
}

impl Checker {
    /// The members `class` and `interfaces`, declarations of one name, do not write alike.
    pub(crate) fn check_merged_members(&mut self, class: Option<&Class>, interfaces: &[&TsInterfaceDecl]) {
        let mut declared: Vec<Member> = Vec::new();
        let own = class.map(class_members);
        for member in own.into_iter().chain(interfaces.iter().map(|i| interface_members(i))).flatten() {
            let Some(first) = declared.iter().find(|earlier| earlier.name == member.name) else {
                declared.push(member);
                continue;
            };
            let name = &member.name;
            let (code, message) = match (first.modifiers, member.modifiers) {
                (Some(theirs), Some(own)) if theirs != own => {
                    (2687, format!("All declarations of '{name}' must have identical modifiers."))
                }
                (Some(_), None) | (None, Some(_)) => (2300, format!("Duplicate identifier '{name}'.")),
                _ => continue,
            };
            for at in [first.at, member.at] {
                self.report_official(code, at, message.clone());
            }
        }
    }
}
