//! The fields for a function that begin with nothing, such as the one where a program may put what hears of an error. A
//! program that never gives one calls nothing through it.

use std::collections::{BTreeMap, BTreeSet};

use crate::compat::is_function;
use crate::model::Model;
use crate::shapes::empty_field_names;

/// The names that every class with a field of that name begins with nothing and declares for a function. Native code
/// makes values of other types for the fields of an object, and never a function.
pub(super) fn find(model: &Model<'_>) -> BTreeSet<String> {
    let mut found: BTreeMap<String, bool> = BTreeMap::new();
    for class in (0..model.classes.len()).filter(|class| model.classes[*class].is_some()) {
        let properties = model.properties_of(class);
        for (name, is_empty) in empty_field_names(model, class) {
            let declared = properties.iter().find(|property| property.name == name);
            let is_unset = is_empty && declared.is_some_and(|property| is_function(&model.program.types, property.ty));
            found.entry(name).and_modify(|all| *all &= is_unset).or_insert(is_unset);
        }
    }
    found.into_iter().filter(|(_, is_unset)| *is_unset).map(|(name, _)| name).collect()
}
