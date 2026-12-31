//! The accessors an interface or a type literal declares: `get name(): string` and `set name(value: string)`.

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Property, well_known};
use rtc_swc::ast::{Expr, TsFnParam, TsGetterSignature, TsSetterSignature, TsTypeElement};

impl Checker {
    /// The property a getter declares, read-only without a setter of its name; TS7033 for one without a type that
    /// its setter does not give either.
    pub(crate) fn getter_signature(
        &mut self,
        getter: &TsGetterSignature,
        members: &[TsTypeElement],
    ) -> Option<Property> {
        let name = self.member_key_name(&getter.key, getter.computed)?;
        let setter = members.iter().find_map(|member| match member {
            TsTypeElement::TsSetterSignature(s) if self.names(&s.key, s.computed, &name) => Some(s),
            _ => None,
        });
        let ty = if let Some(annotation) = getter.type_ann.as_deref() {
            self.resolve(&annotation.type_ann)
        } else if let Some(setter) = setter.filter(|s| annotated(&s.param)) {
            self.signature_decl(std::slice::from_ref(&setter.param), None, None).params.first()?.ty
        } else {
            let (shown, at) = self.signature_name(&getter.key, getter.computed)?;
            let message = format!(
                "Property '{shown}' implicitly has type 'any', because its get accessor lacks a return type annotation."
            );
            self.report_numbered(codes::IMPLICIT_ANY, 7033, at, message);
            well_known::ERROR
        };
        let key = self.signature_key(&getter.key, getter.computed);
        let property = Property { readonly: setter.is_none(), key, ..Property::new(&name, ty) };
        let Some(setter) = setter.filter(|s| annotated(&s.param)) else { return Some(property) };
        let written = self.signature_decl(std::slice::from_ref(&setter.param), None, None).params.first()?.ty;
        let access = property.access;
        Some(property.with_setter(written, access))
    }

    /// The property a setter without a getter declares; TS7032 for one whose parameter has no type.
    pub(crate) fn setter_signature(
        &mut self,
        setter: &TsSetterSignature,
        members: &[TsTypeElement],
    ) -> Option<Property> {
        let name = self.member_key_name(&setter.key, setter.computed)?;
        let has_getter = members.iter().any(
            |member| matches!(member, TsTypeElement::TsGetterSignature(g) if self.names(&g.key, g.computed, &name)),
        );
        if has_getter {
            return None;
        }
        if !annotated(&setter.param)
            && let Some((shown, at)) = self.signature_name(&setter.key, setter.computed)
        {
            let message = format!(
                "Property '{shown}' implicitly has type 'any', because its set accessor lacks a parameter type annotation."
            );
            self.report_numbered(codes::IMPLICIT_ANY, 7032, at, message);
        }
        let signature = self.signature_decl(std::slice::from_ref(&setter.param), None, None);
        let key = self.signature_key(&setter.key, setter.computed);
        Some(Property { key, ..Property::new(&name, signature.params.first()?.ty) })
    }

    /// Whether the key of a member names `name`.
    fn names(&self, key: &Expr, computed: bool, name: &str) -> bool {
        self.member_key_name(key, computed).is_some_and(|own| own == name)
    }
}

/// Whether a parameter of a signature has a type annotation.
fn annotated(param: &TsFnParam) -> bool {
    match param {
        TsFnParam::Ident(ident) => ident.type_ann.is_some(),
        TsFnParam::Array(array) => array.type_ann.is_some(),
        TsFnParam::Rest(rest) => rest.type_ann.is_some(),
        TsFnParam::Object(object) => object.type_ann.is_some(),
    }
}
