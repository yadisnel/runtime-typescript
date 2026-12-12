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
            (_, Type::Union(members)) => {
                let members = members.clone();
                members.iter().any(|m| self.assignable(types, source, *m))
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
