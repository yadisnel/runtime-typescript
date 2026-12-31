//! What the arguments of a call tell of one type parameter: the types of the values given for it, and those
//! that a function given takes. The values decide when what they are together fits what is taken; otherwise what is
//! taken does, as in the official compiler.

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

/// What is told of one type parameter.
#[derive(Clone, Debug, Default)]
pub(crate) struct Candidates {
    /// What the values given for it are together.
    given: Option<TypeId>,
    /// The type of each of them.
    values: Vec<TypeId>,
    /// The types that functions take where the parameter is what they are given.
    taken: Vec<TypeId>,
}

impl Candidates {
    fn given(ty: TypeId) -> Self {
        Self { given: Some(ty), values: vec![ty], taken: Vec::new() }
    }
}

impl Checker {
    /// A candidate for type parameter `param`: widened unless the parameter is `const` or its constraint keeps
    /// literals. One that a function takes gives way to a value that fits it.
    pub(crate) fn add_candidate(&mut self, param: u32, source: TypeId, map: &mut Vec<(u32, TypeId)>) {
        if self.type_param(param).is_infer {
            return self.add_found(param, source, map);
        }
        // What a mapped type told gives way to an argument that tells of the parameter itself.
        if let Some(place) = self.declared.told_by_mapped.iter().position(|told| *told == param) {
            self.declared.told_by_mapped.swap_remove(place);
            map.retain(|(known, _)| *known != param);
        }
        let is_taken = self.declared.found.in_parameter && !self.declared.found.either_way;
        let place = map.iter().position(|(known, _)| *known == param);
        let mut candidates = match place {
            Some(place) => {
                self.declared.found.candidates.remove(&param).unwrap_or_else(|| Candidates::given(map[place].1))
            }
            None => Candidates::default(),
        };
        if is_taken {
            candidates.taken.push(source);
        } else {
            candidates.values.push(source);
            candidates.given = Some(candidates.given.map_or(source, |known| self.wider_candidate(known, source)));
        }
        let chosen = self.chosen_candidate(&candidates).unwrap_or(source);
        self.declared.found.candidates.insert(param, candidates);
        match place {
            Some(place) => map[place].1 = chosen,
            None => map.push((param, chosen)),
        }
    }

    /// What `candidates` say together: the values, when what they are fits something that a function takes and each of
    /// them fits it; otherwise the narrowest type of those taken.
    fn chosen_candidate(&mut self, candidates: &Candidates) -> Option<TypeId> {
        let given = candidates.given;
        let decides = |c: &mut Self, given: TypeId| {
            candidates.taken.is_empty()
                || given != well_known::NEVER
                    && candidates.taken.iter().any(|taken| c.assignable(given, *taken))
                    && candidates.values.iter().all(|value| c.assignable(*value, given))
        };
        if let Some(given) = given.filter(|given| decides(self, *given)) {
            return Some(given);
        }
        candidates.taken.iter().copied().reduce(|known, next| if self.assignable(next, known) { next } else { known })
    }

    /// What two values given for one type parameter are together. They are compared without `null` and `undefined`, which
    /// the result keeps from either. A later candidate that the first fits is the wider one, and replaces it. Without a
    /// common supertype the first stays, and the argument that gave the other one does not fit.
    fn wider_candidate(&mut self, first: TypeId, candidate: TypeId) -> TypeId {
        let nullish = [well_known::NULL, well_known::UNDEFINED];
        let (first_core, candidate_core) = (self.without(first, &nullish), self.without(candidate, &nullish));
        // Literals of one primitive join in a union, as the official compiler's common supertype does.
        let chosen = if self.literals_of_one_primitive(&[first_core, candidate_core]) {
            self.types.union(&[first_core, candidate_core])
        } else {
            self.common_candidate(first_core, candidate_core)
        };
        let mut members = vec![chosen];
        for both in [first, candidate] {
            members.extend(self.types.members(both).into_iter().filter(|m| nullish.contains(m)));
        }
        self.types.union(&members)
    }

    /// Whether every member of `types` is a literal and all are literals of one primitive or members of one enum.
    fn literals_of_one_primitive(&self, types: &[TypeId]) -> bool {
        let base = |m: TypeId| match self.types.get(m) {
            Type::StringLiteral(_) => Some((well_known::STRING, None)),
            Type::NumberLiteral(_) => Some((well_known::NUMBER, None)),
            Type::BigIntLiteral(_) => Some((well_known::BIGINT, None)),
            Type::BooleanLiteral(_) => Some((well_known::BOOLEAN, None)),
            // The members of one enum join in it.
            Type::EnumMember { enum_id, .. } => Some((well_known::NEVER, Some(*enum_id))),
            _ => None,
        };
        let members: Vec<TypeId> = types.iter().flat_map(|t| self.types.members(*t)).collect();
        let bases: Vec<Option<(TypeId, Option<u32>)>> = members.into_iter().map(base).collect();
        bases.first().copied().flatten().is_some_and(|first| bases.iter().all(|b| *b == Some(first)))
    }
}
