//! Which example shows a type that has none of its own: that of what takes it or gives it (062 FR-007).

use std::collections::{HashMap, HashSet};

use crate::package::{Item, ModuleDoc, Package};

/// How many types can be between one and what has the example.
const DEPTH: usize = 4;

/// A symbol and its module.
type Place<'p> = (&'p ModuleDoc, &'p Item);

/// The symbols of a package by the names that their declarations write.
pub struct Shown<'p> {
    users: HashMap<&'p str, Vec<Place<'p>>>,
}

impl<'p> Shown<'p> {
    /// Reads the declarations of a package.
    #[must_use]
    pub fn of(package: &'p Package) -> Self {
        let mut users: HashMap<&str, Vec<Place<'p>>> = HashMap::new();
        for module in &package.modules {
            for item in module.items.iter().filter(|item| item.from.is_none()) {
                let names: HashSet<&str> = std::iter::once(item).chain(&item.members).flat_map(names).collect();
                for name in names.into_iter().filter(|name| *name != item.own_name()) {
                    users.entry(name).or_default().push((module, item));
                }
            }
        }
        Self { users }
    }

    /// The symbol whose example shows `item` of `module`: the nearest one, of the same module when there is one.
    #[must_use]
    pub fn example_of(&self, module: &ModuleDoc, item: &'p Item) -> Option<Place<'p>> {
        let mut near = vec![item.own_name()];
        for _ in 0..DEPTH {
            let users: Vec<Place<'p>> =
                near.iter().filter_map(|name| self.users.get(name)).flatten().copied().collect();
            let with_example = || users.iter().filter(|(_, user)| !user.comment.examples.is_empty());
            let own = with_example().find(|(of, _)| of.name == module.name);
            if let Some(found) = own.or_else(|| with_example().next()) {
                return Some(*found);
            }
            near = users.iter().map(|(_, user)| user.own_name()).collect();
            near.sort_unstable();
            near.dedup();
        }
        None
    }
}

/// The names that a declaration writes.
fn names(item: &Item) -> impl Iterator<Item = &str> {
    item.signature.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$').filter(|name| !name.is_empty())
}
