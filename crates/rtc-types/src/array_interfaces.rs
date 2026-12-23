//! Interfaces that only give a name to an array type: `interface Row extends Array<string> {}` (009 FR-001). The checker
//! sees each one as an object with the members of an array, as its messages show it. What reads the program sees the
//! array that its values are.

use rtc_swc::ast::TsInterfaceDecl;

use crate::binder::{Checker, offset};
use crate::builtins::{MUTATING_ARRAY_MEMBERS, READONLY_ARRAY_MEMBERS};
use crate::codes;
use crate::intern::{Interner, NUMBER_INDEX_KEY, Property, Type, TypeId};

/// A member that only an array that can change has.
const ADDS: &str = "push";
/// A member of every array that a type with places alone does not have.
const JOINS: &str = "concat";

/// Whether every array has the member `name`, or every one that can change.
fn is_of_arrays(name: &str) -> bool {
    name == NUMBER_INDEX_KEY || READONLY_ARRAY_MEMBERS.contains(&name) || MUTATING_ARRAY_MEMBERS.contains(&name)
}

/// The array type that an object with `properties` is, when they are the members of an array and no other.
fn array_of(properties: &[Property]) -> Option<Type> {
    let named = |name: &str| properties.iter().find(|property| property.name == name);
    let places = named(NUMBER_INDEX_KEY)?;
    named(JOINS)?;
    let readonly = named(ADDS).is_none();
    let is_array = properties.iter().all(|property| is_of_arrays(&property.name));
    is_array.then_some(Type::Array { element: places.ty, readonly })
}

impl Interner {
    /// Whether the object type `ty` is an array with another name.
    pub(crate) fn is_array_interface(&self, ty: TypeId) -> bool {
        matches!(self.get(ty), Type::Object { properties, calls } if calls.is_empty() && array_of(properties).is_some())
    }

    /// Makes each type that is an array with another name the array. The checker is done with them.
    pub(crate) fn open_array_interfaces(&mut self) {
        for ty in self.all_mut() {
            if let Type::Object { properties, calls } = ty
                && calls.is_empty()
                && let Some(array) = array_of(properties)
            {
                *ty = array;
            }
        }
    }
}

impl Checker {
    /// `strict::array-property` when `interface` gives an array type a property of its own, or one of another type that
    /// it extends: an array has its elements and nothing else.
    pub(crate) fn check_array_interface(&mut self, interface: &TsInterfaceDecl) {
        let mut parents = Vec::new();
        for clause in &interface.extends {
            parents.extend(self.heritage_type(clause));
        }
        if !parents.iter().any(|parent| self.types.is_array_interface(*parent)) {
            return;
        }
        parents.push(self.object_type(&interface.body.body, true));
        let properties = parents.iter().flat_map(|parent| self.types.declared_properties(*parent));
        let Some(added) = properties.into_iter().find(|property| !is_of_arrays(&property.name)) else { return };
        let (name, at) = (&interface.id.sym, interface.id.span);
        self.diagnostics.push(crate::Diagnostic {
            code: codes::ARRAY_PROPERTY,
            file: self.file,
            start: offset(at.lo),
            end: offset(at.hi),
            message: format!("an array has no place for the property '{}'", added.name),
            label: format!("'{name}' is an array with more properties"),
            official: 0,
        });
    }
}
