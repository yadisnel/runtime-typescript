//! The members that every object inherits from `Object`. A type may declare one, as `interface Shown { toString(): string }`
//! does, and TypeScript takes for it an object that has none of its own: `const shown: Shown = {}`. Such an object has no
//! field for it.

use rtc_swc::ast::{ObjectLit, PropOrSpread};
use rtc_types::intern::{Interner, Place, Property, TypeId, well_known};

use crate::model::Model;
use crate::subst::{Env, apply, open};

/// The members every value has, all of them functions.
const COMMON_MEMBERS: &[&str] =
    &["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"];

/// Whether every value has a member `name`, its own or the one of `Object`.
#[must_use]
pub fn is_inherited(name: &str) -> bool {
    COMMON_MEMBERS.contains(&name)
}

/// Those of these members that a spread of `object`, a literal of `file`, may copy: the type of the source declares them
/// as its own, and the source may have none all the same.
pub(crate) fn copied(
    model: &Model<'_>,
    types: &mut Interner,
    (file, object): (usize, &ObjectLit),
    env: &Env,
) -> Vec<String> {
    let mut names = Vec::new();
    for prop in &object.props {
        let PropOrSpread::Spread(spread) = prop else { continue };
        let ty = model.program.type_of(file, &spread.expr).unwrap_or(well_known::ERROR);
        let ty = apply(types, ty, env);
        for member in types.members(ty) {
            let member = open(types, member);
            let own = types.declared_properties(member).into_iter().filter(|p| p.place != Place::Prototype);
            names.extend(own.map(|p| p.name).filter(|name| is_inherited(name)));
        }
    }
    names
}

/// The property of an object that may lack it, since the one it was copied from may.
fn maybe(property: Property) -> Property {
    let optional = property.optional || is_inherited(&property.name);
    Property { optional, ..property }
}

/// `property` as an object literal has it: none for an inherited member that the literal neither writes nor copies.
pub(crate) fn of_literal(property: Property, is_written: bool, copied: &[String]) -> Option<Property> {
    if is_written || !is_inherited(&property.name) {
        return Some(property);
    }
    copied.contains(&property.name).then(|| maybe(property))
}

/// The properties of the object that the rest of an object pattern makes, whose type is `ty`.
#[must_use]
pub fn rest_properties(types: &Interner, ty: TypeId) -> Vec<Property> {
    types.declared_properties(ty).into_iter().map(maybe).collect()
}
