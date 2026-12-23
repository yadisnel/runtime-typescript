//! Where the official compiler gives up because there is too much to compare (007 FR-004): the types of an array literal
//! with a great many shapes (TS2590), and two unions whose members are compared one by one (TS2859).

use crate::binder::Checker;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::relate::Relations;
use rtc_swc::common::Span;

/// How many comparisons of the members of a union are made before the rest are estimated.
const COMPARED: usize = 100_000;

/// The most comparisons that reducing a union may be estimated to need.
const MOST_ESTIMATED: usize = 1_000_000;

/// The most structural comparisons one relation may make.
const MOST_RELATED: usize = 2_000_000;

/// How many members the unions have whose origin is kept: the comparison of two smaller ones ends soon.
const LARGE_UNION: usize = 1_000;

impl Checker {
    /// Reports at `at` the literal of an array whose elements, of the types `elements`, have too many shapes for each to
    /// be compared with the others; whether they have.
    pub(crate) fn check_shapes(&mut self, elements: &[TypeId], at: Span) -> bool {
        let mut distinct = std::collections::HashSet::new();
        let types: Vec<TypeId> = elements.iter().copied().filter(|ty| distinct.insert(*ty)).collect();
        if !self.has_too_many_shapes(&types) {
            return false;
        }
        let message = "Expression produces a union type that is too complex to represent.".to_owned();
        self.report_official(2590, at, message);
        true
    }

    /// Only the members with a structure are compared with all the others, the last first.
    fn has_too_many_shapes(&self, types: &[TypeId]) -> bool {
        let mut compared = 0;
        for (visited, ty) in types.iter().rev().enumerate() {
            if !matches!(self.types.get(*ty), Type::Object { .. } | Type::Instance { .. } | Type::Intersection(_)) {
                continue;
            }
            compared += types.len() - 1;
            if compared > COMPARED {
                return COMPARED / (visited + 1) * types.len() > MOST_ESTIMATED;
            }
        }
        false
    }

    /// The message of TS2859 when comparing `source` with `target` was given up, whose next error is that one.
    pub(crate) fn excessive_comparison(&mut self, source: TypeId, target: TypeId) -> Option<String> {
        if !self.relations.given_up.contains(&(source, target)) {
            return None;
        }
        self.declared.next_official = Some(2859);
        let (source, target) = (self.types.display(source), self.types.display(target));
        Some(format!("Excessive complexity comparing types '{source}' and '{target}'."))
    }
}

impl Interner {
    /// Keeps that `whole` is the intersection of `parts`, when it is a large union.
    pub(crate) fn record_crossed(&mut self, whole: TypeId, parts: &[TypeId]) {
        if whole != well_known::ERROR && matches!(self.get(whole), Type::Union(members) if members.len() >= LARGE_UNION)
        {
            self.crossed.insert(whole, parts.to_vec());
        }
    }
}

impl Relations {
    /// How two unions relate when that is known without comparing their members: an intersection fits each of its parts,
    /// and one with too many members for the other does not fit.
    pub(crate) fn large_unions(&mut self, types: &Interner, source: TypeId, target: TypeId) -> Option<bool> {
        if matches!(types.get(target), Type::Union(choices) if choices.contains(&source)) {
            return Some(true);
        }
        let (Type::Union(members), Type::Union(choices)) = (types.get(source), types.get(target)) else { return None };
        if types.crossed.get(&source).is_some_and(|parts| parts.contains(&target)) {
            return Some(true);
        }
        let structural = members.iter().filter(|member| matches!(types.get(**member), Type::Intersection(_))).count();
        // Each is compared, on average, with half of the other's members before one takes it.
        if structural.saturating_mul(choices.len() / 2) <= MOST_RELATED {
            return None;
        }
        self.given_up.insert((source, target));
        Some(false)
    }
}
