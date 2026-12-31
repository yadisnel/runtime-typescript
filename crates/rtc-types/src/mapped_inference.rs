//! Inference through the mapped types of the library: `Record<K, V>` learns `K` from the names of the
//! properties of a value and `V` from their types, and `Partial<T>`, `Readonly<T>` and `Required<T>` learn `T` from the
//! value itself. `Pick<T, K>` learns `K` from the names of the properties.

use crate::binder::Checker;
use crate::intern::{Property, Type, TypeId};

impl Checker {
    /// Infers the type parameters of `params` that the utility type `name` over `args` names, from a value of type
    /// `source`.
    pub(crate) fn infer_mapped(
        &mut self,
        (name, args): (&str, &[TypeId]),
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        if let Type::Utility { name: from, args: given } = self.types.get(source).clone() {
            if from == name {
                for (arg, given) in args.iter().zip(given) {
                    self.infer(*arg, given, params, map);
                }
            }
            return;
        }
        let expanded = self.types.expand(source);
        if let Some(kinds) = crate::spread_tuples::spread_kinds(name) {
            return self.infer_spread_tuple((&kinds, args), expanded, params, map);
        }
        if crate::waiting_places::waits_at_place(name) {
            let target = self.types.intern(Type::Utility { name: name.to_owned(), args: args.to_vec() });
            if self.types.template(target).is_none() {
                return self.infer_branches(target, source, params, map);
            }
            return self.infer_through_mapped((target, name, args), expanded, params, map);
        }
        let Type::Object { calls, .. } = self.types.get(expanded).clone() else { return };
        let properties = self.types.declared_properties(expanded);
        match (name, args) {
            ("Record", [keys, value]) if !properties.is_empty() => {
                let names: Vec<TypeId> = properties.iter().map(|p| self.types.key_of(p)).collect();
                let names = self.types.union(&names);
                self.infer(*keys, names, params, map);
                let types: Vec<TypeId> = properties.iter().map(|p| p.ty).collect();
                let types = self.types.union(&types);
                self.infer(*value, types, params, map);
            }
            ("Partial" | "Required" | "Readonly", [mapped]) => {
                let undo = |p: Property| Property {
                    optional: name == "Required" && p.optional,
                    readonly: name != "Readonly" && p.readonly,
                    ..p
                };
                let whole = self.types.object(properties.into_iter().map(undo).collect(), calls);
                // Another argument that tells of the type itself comes first.
                self.infer_last(*mapped, whole, params, map);
            }
            // The keys of `Pick<T, K>` are those that the value has.
            ("Pick", [_, keys]) => {
                let names: Vec<TypeId> = properties.iter().map(|p| self.types.key_of(p)).collect();
                let names = self.types.union(&names);
                self.infer_last(*keys, names, params, map);
            }
            _ => {}
        }
    }

    /// Infers what `source` tells of the type parameters that nothing else has told of yet.
    pub(crate) fn infer_last(&mut self, target: TypeId, source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        let outer = std::mem::take(&mut self.declared.told_by_mapped);
        let mut told = Vec::new();
        self.infer(target, source, params, &mut told);
        self.declared.told_by_mapped = outer;
        self.add_told(told, map);
    }
}
