//! The type of what `comptime` gives (JD-082). The result is in read-only memory, so no part of it can be
//! written: its arrays, tuples, objects and collections are the read-only ones. A result with objects of a class, whose
//! methods may write them, or with a `Date` or a `Uint8Array`, keeps its type: each core has a copy of its own.

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId};
use crate::type_order::Declared;

/// The global that evaluates a function during the build.
const COMPTIME: &str = "comptime";
/// The collections with a read-only interface, and its name.
const READ_ONLY: [(&str, &str); 2] = [("Map", "ReadonlyMap"), ("Set", "ReadonlySet")];

/// How many types one inside another a result may have, and how many in all. A generic type that uses itself with a
/// longer argument has no last one, and such a result is not serializable.
const MOST_LEVELS: usize = 100;
const MOST_TYPES: usize = 10_000;

/// The types of a result that are being made read-only, or are.
#[derive(Default)]
struct ReadOnly {
    /// What each type became.
    made: HashMap<TypeId, TypeId>,
    /// The types around the one being made, each with the generic that names it when a part of it names it.
    open: HashMap<TypeId, Option<u32>>,
}

impl Checker {
    /// The type of the call at `span` of `callee`, which gives a value of type `ty`.
    pub(crate) fn build_result(&mut self, callee: &Expr, span: Span, ty: TypeId) -> TypeId {
        if !self.is_comptime(callee) {
            return ty;
        }
        let interfaces = crate::interfaces_of(self, crate::lang_classes::interfaces());
        if self.is_written_by_code((ty, 0), &interfaces, &mut HashSet::new()) {
            self.ir.copied_results.insert((self.file, span));
            return ty;
        }
        self.read_only(ty, &interfaces, &mut ReadOnly::default())
    }

    /// Whether `callee` is the `comptime` of the environment.
    fn is_comptime(&self, callee: &Expr) -> bool {
        let Expr::Ident(name) = crate::flow::unparenthesized(callee) else { return false };
        let Some(index) = self.lookup(&name.sym).filter(|_| &*name.sym == COMPTIME) else { return false };
        Some(self.symbols[index].file) == self.declared.environment
    }

    /// Whether a value of type `ty`, inside `level` other types, has an object whose methods may change it. It may have one
    /// when its types do not end.
    fn is_written_by_code(
        &mut self,
        (ty, level): (TypeId, usize),
        interfaces: &HashMap<String, u32>,
        seen: &mut HashSet<TypeId>,
    ) -> bool {
        if level == MOST_LEVELS || seen.len() > MOST_TYPES {
            return true;
        }
        let opened = self.types.expand(ty);
        if !seen.insert(opened) {
            return false;
        }
        let parts = match self.types.interface_among(interfaces, ty) {
            Some((name, arguments)) if READ_ONLY.iter().any(|(collection, _)| *collection == name) => arguments,
            Some(_) => return true,
            None if self.types.is_of_class(opened) => return true,
            None => match self.types.get(opened).clone() {
                Type::Array { element, .. } => vec![element],
                Type::Tuple { elements, .. } => elements,
                Type::Union(members) | Type::Intersection(members) => members,
                Type::Object { properties, .. } => properties.into_iter().map(|property| property.ty).collect(),
                _ => return false,
            },
        };
        parts.into_iter().any(|part| self.is_written_by_code((part, level + 1), interfaces, seen))
    }

    /// `ty` with every part read-only.
    fn read_only(&mut self, ty: TypeId, interfaces: &HashMap<String, u32>, known: &mut ReadOnly) -> TypeId {
        let opened = self.types.expand(ty);
        if let Some(made) = known.made.get(&opened) {
            return *made;
        }
        if let Some(name) = known.open.get(&opened).copied() {
            let shown = self.types.display(ty);
            let generic = name.unwrap_or_else(|| self.types.new_generic(&shown, Vec::new()));
            self.types.places.derive(Declared::Generic(generic), "readonly", (None, &[opened]));
            known.open.insert(opened, Some(generic));
            return self.types.intern(Type::Instance { generic, args: Vec::new() });
        }
        known.open.insert(opened, None);
        let made = self.read_only_parts((ty, opened), interfaces, known);
        let name = known.open.remove(&opened).flatten();
        if let Some(generic) = name {
            self.set_generic_body(generic, made);
        }
        // One that is read-only already keeps its name.
        let made = if made == opened { ty } else { made };
        known.made.insert(opened, made);
        made
    }

    fn read_only_parts(
        &mut self,
        (ty, opened): (TypeId, TypeId),
        interfaces: &HashMap<String, u32>,
        known: &mut ReadOnly,
    ) -> TypeId {
        let mut each = |c: &mut Self, types: Vec<TypeId>| -> Vec<TypeId> {
            types.into_iter().map(|part| c.read_only(part, interfaces, known)).collect()
        };
        if let Some((name, arguments)) = self.types.interface_among(interfaces, ty) {
            let read_only = READ_ONLY.iter().find(|(collection, _)| *collection == name);
            let arguments = each(self, arguments);
            let generic = read_only.and_then(|(_, name)| self.library_generic_type(name));
            return generic
                .map_or(opened, |(_, generic)| self.types.intern(Type::Instance { generic, args: arguments }));
        }
        match self.types.get(opened).clone() {
            Type::Array { element, .. } => {
                let element = each(self, vec![element])[0];
                self.types.intern(Type::Array { element, readonly: true })
            }
            Type::Tuple { elements, shape, .. } => {
                let elements = each(self, elements);
                self.types.intern(Type::Tuple { elements, readonly: true, shape })
            }
            Type::Union(members) => {
                let members = each(self, members);
                self.types.union(&members)
            }
            Type::Object { properties, calls } if calls.is_empty() => {
                let types = each(self, properties.iter().map(|property| property.ty).collect());
                let parts = properties.into_iter().zip(types);
                let properties =
                    parts.map(|(property, ty)| Property { ty, readonly: true, setter: None, ..property }).collect();
                self.types.object_like(opened, Type::Object { properties, calls })
            }
            _ => opened,
        }
    }
}
