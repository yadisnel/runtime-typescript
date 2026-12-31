//! The generic methods that an object literal may have. A method of a class has its code once for each list of type
//! arguments that the program calls it with. A literal keeps a function in a field, and a function that is a value has
//! one code, so its type parameters can only be ones that this code never needs to know.

use rtc_swc::ast::{ObjectLit, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::inherited_members::written;
use crate::intern::{Interner, Property, Signature, Type, TypeId, well_known};
use crate::strict_rules::Rules;

/// `strict::generic-member`, an object literal with a method that needs its type arguments.
pub(crate) const GENERIC_MEMBER: &str = "strict::generic-member";

impl Interner {
    /// Whether each type parameter of `signature` is only the whole type of some of its parameters, as the `S` of
    /// `has<S>(value: S): boolean`. A function that takes any value there stands for all of its type arguments.
    #[must_use]
    pub fn takes_any_argument(&self, signature: &Signature) -> bool {
        let own = &signature.type_params;
        let is_told = |ty: TypeId| !self.mentions_any(ty, own);
        let is_whole = |ty: TypeId| matches!(self.get(ty), Type::Param(param) if own.contains(param));
        let predicate = signature.predicate.and_then(|predicate| predicate.ty);
        signature.params.iter().all(|param| is_told(param.ty) || !param.rest && is_whole(param.ty))
            && [Some(signature.ret), predicate, signature.this].into_iter().flatten().all(is_told)
    }

    /// `signature` as the one of a function that is a value: what a type parameter extends goes where it was, or any
    /// value. None when its code depends on the type arguments.
    pub fn as_value(&mut self, signature: &Signature) -> Option<Signature> {
        if !self.takes_any_argument(signature) {
            return None;
        }
        let any: Vec<(u32, TypeId)> = signature.type_params.iter().map(|own| (*own, well_known::UNKNOWN)).collect();
        let stands = |own: &u32| {
            let ty = self.constraint(*own).map(|ty| self.substitute(ty, &any));
            (*own, ty.filter(|ty| *ty != well_known::NEVER).unwrap_or(well_known::UNKNOWN))
        };
        let stands: Vec<(u32, TypeId)> = signature.type_params.iter().map(stands).collect();
        Some(self.substitute_signature(&Signature { type_params: Vec::new(), ..signature.clone() }, &stands))
    }

    /// Whether a function of type `ty` depends on its type arguments. One with overloads has one code that answers for all
    /// of them, with the constraints in the place of its type parameters.
    #[must_use]
    pub fn needs_type_arguments(&self, ty: TypeId) -> bool {
        self.members(ty).into_iter().any(|member| match self.get(member) {
            Type::Object { calls, .. } => matches!(calls.as_slice(), [only] if !self.takes_any_argument(only)),
            Type::Instance { generic, .. } if self.generic_body(*generic) != member => {
                self.needs_type_arguments(self.generic_body(*generic))
            }
            _ => false,
        })
    }
}

/// `strict::generic-member` for each method of `object`, whose type is `ty`, that needs its type arguments: at its name,
/// or at the spread that gives it.
pub(crate) fn check(rules: &mut Rules<'_>, object: &ObjectLit, ty: TypeId) {
    let properties = rules.program.types.declared_properties(ty);
    let generic: Vec<&Property> =
        properties.iter().filter(|property| rules.program.types.needs_type_arguments(property.ty)).collect();
    if generic.is_empty() {
        return;
    }
    let written: Vec<(String, Span)> = object.props.iter().filter_map(written).collect();
    let spread = object.props.iter().find_map(|prop| match prop {
        PropOrSpread::Spread(spread) => Some(spread.expr.span()),
        PropOrSpread::Prop(_) => None,
    });
    for property in generic {
        let at = written.iter().find(|(name, _)| *name == property.name).map(|(_, at)| *at);
        let Some(at) = at.or(spread.filter(|_| !property.optional)) else { continue };
        let name = &property.name;
        let message = format!("the generic method '{name}' of an object literal has one code for all its types");
        let label = format!("'{name}' takes type parameters");
        rules.emit_at(GENERIC_MEMBER, at, message, label);
    }
}
