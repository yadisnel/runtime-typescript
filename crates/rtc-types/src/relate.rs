//! Relations between types (007 T008, FR-004): assignability, structural for object types, with a cache keyed by the
//! pair of interned types.

use std::collections::HashMap;

use crate::intern::{Access, Interner, Property, Signature, Type, TypeId, well_known};

/// Assignability with its cache.
#[derive(Debug, Default)]
pub struct Relations {
    cache: HashMap<(TypeId, TypeId), bool>,
}

impl Relations {
    /// Whether a value of type `source` may be assigned where `target` is expected.
    pub fn assignable(&mut self, types: &Interner, source: TypeId, target: TypeId) -> bool {
        if source == target {
            return true;
        }
        if let Some(known) = self.cache.get(&(source, target)) {
            return *known;
        }
        // A cycle through recursive object types holds while it is being decided.
        self.cache.insert((source, target), true);
        let result = self.decide(types, source, target);
        self.cache.insert((source, target), result);
        result
    }

    fn decide(&mut self, types: &Interner, source: TypeId, target: TypeId) -> bool {
        match (types.get(source), types.get(target)) {
            (Type::Error | Type::Never, _)
            | (_, Type::Error | Type::Unknown)
            | (Type::Undefined, Type::Void)
            | (Type::BooleanLiteral(_), Type::Boolean)
            | (Type::NumberLiteral(_), Type::Number)
            | (Type::StringLiteral(_), Type::String) => true,
            (Type::Union(members), _) => {
                let members = members.clone();
                members.iter().all(|m| self.assignable(types, *m, target))
            }
            // A type parameter is assignable where its constraint is, `unknown` when it has none; a target that is
            // a type parameter takes only that parameter (equal ids are handled above).
            (Type::Param(param), _) => {
                let constraint = types.constraint(*param).unwrap_or(well_known::UNKNOWN);
                constraint != source && self.assignable(types, constraint, target)
            }
            (_, Type::Union(members)) => {
                let members = members.clone();
                members.iter().any(|m| self.assignable(types, source, *m))
            }
            // A primitive, an array or a tuple fits an object type through its apparent members.
            (
                Type::String
                | Type::StringLiteral(_)
                | Type::Number
                | Type::NumberLiteral(_)
                | Type::Array { .. }
                | Type::Tuple { .. },
                Type::Object { properties, calls },
            ) if calls.is_empty() => {
                let properties = properties.clone();
                self.apparent_fit(types, source, &properties)
            }
            (Type::Object { properties: sp, calls: sc }, Type::Object { properties: tp, calls: tc }) => {
                let (sp, sc, tp, tc) = (sp.clone(), sc.clone(), tp.clone(), tc.clone());
                self.object_to_object(types, &sp, &sc, &tp, &tc)
            }
            (Type::Array { element: se, readonly: sr }, Type::Array { element: te, readonly: tr }) => {
                let (se, te, fits) = (*se, *te, *tr || !*sr);
                fits && self.assignable(types, se, te)
            }
            (Type::Tuple { elements, readonly: sr }, Type::Array { element, readonly: tr }) => {
                let (elements, element, fits) = (elements.clone(), *element, *tr || !*sr);
                fits && elements.iter().all(|e| self.assignable(types, *e, element))
            }
            (Type::Tuple { elements: se, readonly: sr }, Type::Tuple { elements: te, readonly: tr }) => {
                let (se, te, fits) = (se.clone(), te.clone(), *tr || !*sr);
                fits && se.len() == te.len() && se.iter().zip(&te).all(|(a, b)| self.assignable(types, *a, *b))
            }
            // A class value is the class itself (equal ids are handled above): another class is another value,
            // whatever its statics.
            _ => false,
        }
    }

    /// Whether the apparent members of `source` fit `properties`.
    fn apparent_fit(&mut self, types: &Interner, source: TypeId, properties: &[Property]) -> bool {
        properties.iter().all(|wanted| {
            wanted.optional
                || apparent_member(types, source, &wanted.name)
                    .is_some_and(|found| self.assignable(types, found, wanted.ty))
        })
    }

    fn object_to_object(
        &mut self,
        types: &Interner,
        source: &[Property],
        source_calls: &[Signature],
        target: &[Property],
        target_calls: &[Signature],
    ) -> bool {
        for wanted in target {
            match source.iter().find(|p| p.name == wanted.name) {
                Some(found) => {
                    // A private or protected member makes the type nominal: the source must have the same one.
                    let nominal = found.access != Access::Public || wanted.access != Access::Public;
                    if (nominal && found.access != wanted.access)
                        || (found.optional && !wanted.optional)
                        || !self.assignable(types, found.ty, wanted.ty)
                    {
                        return false;
                    }
                }
                None if wanted.optional => {}
                None => return false,
            }
        }
        target_calls.iter().all(|t| source_calls.iter().any(|s| self.signature(types, s, t)))
    }

    /// A function of `source` where one of `target` is expected: no more required parameters than the target passes,
    /// each target parameter assignable to the source one (`strictFunctionTypes`), and the return assignable unless
    /// the target returns `void`.
    fn signature(&mut self, types: &Interner, source: &Signature, target: &Signature) -> bool {
        if target.max_args().is_some_and(|max| source.min_args() > max) {
            return false;
        }
        let params_fit = source.params.iter().zip(&target.params).all(|(s, t)| self.assignable(types, t.ty, s.ty));
        params_fit && (target.ret == well_known::VOID || self.assignable(types, source.ret, target.ret))
    }
}

/// The type of member `name` of a primitive, an array or a tuple, as far as relations need it: `length` is a
/// number; the other members the library declares read as the error type, which fits any target.
fn apparent_member(types: &Interner, source: TypeId, name: &str) -> Option<TypeId> {
    let names: &[&str] = match types.get(source) {
        Type::String | Type::StringLiteral(_) => crate::builtins::STRING_MEMBERS,
        Type::Number | Type::NumberLiteral(_) => crate::builtins::NUMBER_MEMBERS,
        _ => crate::builtins::READONLY_ARRAY_MEMBERS,
    };
    let array = matches!(types.get(source), Type::Array { .. } | Type::Tuple { .. });
    if name == "length" && (array || matches!(types.get(source), Type::String | Type::StringLiteral(_))) {
        return Some(well_known::NUMBER);
    }
    let mutating = array && crate::builtins::MUTATING_ARRAY_MEMBERS.contains(&name);
    (names.contains(&name) || mutating).then_some(well_known::ERROR)
}
