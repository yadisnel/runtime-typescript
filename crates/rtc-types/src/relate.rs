//! Relations between types (007 T008, FR-004): assignability, structural for object types, with a cache keyed by the
//! pair of interned types.

use std::collections::HashMap;

use crate::intern::{
    Access, Interner, NUMBER_INDEX_KEY, Parameter, Place, Predicate, Property, STRING_INDEX_KEY, Signature, Type,
    TypeId, well_known,
};
use crate::tuple_relations::first_by_place;
use crate::tuples::TupleShape;

/// Assignability with its cache.
#[derive(Clone, Debug, Default)]
pub struct Relations {
    pub(crate) cache: HashMap<(TypeId, TypeId), bool>,
    /// The answers found while `asking`. A relation found so notes no tuple as an array that can be written, so it is
    /// found again when a value makes use of it.
    pub(crate) asked: HashMap<(TypeId, TypeId), bool>,
    /// Whether no value goes from the one type to the other: a conditional type, a test that narrows, an overload tried.
    pub(crate) asking: bool,
    /// The generics whose instances are being expanded on the way to the current comparison, outermost first.
    pub(crate) expanding: Vec<u32>,
    /// The pairs of unions with too many members to compare.
    pub(crate) given_up: std::collections::HashSet<(TypeId, TypeId)>,
    /// How each generic compared so far uses its parameters, with the body it was measured on.
    pub(crate) variances: HashMap<u32, (TypeId, crate::variance::Measured)>,
}

/// How many times one generic may be expanded on one comparison path before its instances are taken as related,
/// as the official compiler's check for deeply nested types does.
const NESTING: usize = 3;

/// How deep one comparison may expand instances at all.
const MAX_EXPANSIONS: usize = 100;

impl Relations {
    /// Whether a value of type `source` may be assigned where `target` is expected.
    pub fn assignable(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        if source == target {
            return true;
        }
        let pair = (source, target);
        let asked = if self.asking { self.asked.get(&pair) } else { None };
        if let Some(known) = self.cache.get(&pair).or(asked) {
            return *known;
        }
        // A cycle through recursive object types holds while it is being decided.
        self.answers().insert(pair, true);
        let result = self.decide(types, source, target);
        self.answers().insert(pair, result);
        result
    }

    /// Whether a value of type `source` would fit `target`, where none is given.
    pub fn would_fit(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        let before = std::mem::replace(&mut self.asking, true);
        let fits = self.assignable(types, source, target);
        self.asking = before;
        fits
    }

    /// Where the answers found now are kept.
    fn answers(&mut self) -> &mut HashMap<(TypeId, TypeId), bool> {
        if self.asking { &mut self.asked } else { &mut self.cache }
    }

    /// How many pairs of types have been compared.
    pub(crate) fn compared(&self) -> usize {
        self.cache.len() + self.asked.len()
    }

    fn decide(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        if let Some(related) = self.large_unions(types, source, target) {
            return related;
        }
        let (from, to) = (types.get(source).clone(), types.get(target).clone());
        if self.part_fits(types, &from, (&to, target)) {
            return true;
        }
        let by_name = self.instances(types, (&from, source), (&to, target));
        if let Some(related) = by_name.or_else(|| self.unknown_fits(types, source, target)) {
            return related;
        }
        let fits = fits_by_kind(&from, &to) || self.fits_by_constraint(types, source, &to);
        if fits || self.fits_mapped(types, source, target) {
            return true;
        }
        match (&from, &to) {
            (from, Type::Template { .. }) if from.is_text() => self.template_fits(types, source, target),
            (Type::Union(members), _) => members.iter().all(|m| self.assignable(types, *m, target)),
            (_, Type::Intersection(members)) => members.iter().all(|m| self.fits_part(types, source, *m)),
            (Type::Intersection(members), _) => self.conjunction(types, source, members, (&to, target)),
            // An enum member fits where its value fits; a numeric enum takes `number` and the literals of its values.
            // A member fits a union that has it, or one of whose members takes its value.
            (Type::EnumMember { .. }, Type::Union(members)) => self.fits_a_member(types, source, members),
            (Type::EnumMember { value, .. }, _) => self.assignable(types, *value, target),
            (Type::Number, Type::EnumMember { value, .. }) => !matches!(types.get(*value), Type::StringLiteral(_)),
            (Type::NumberLiteral(_), Type::EnumMember { value, .. }) => *value == source,
            // A type parameter is assignable where its constraint is, `unknown` when it has none; a target that is
            // a type parameter takes only that parameter (equal ids are handled above).
            (Type::Param(param), _) => self.param_fits(types, *param, source, (&to, target)),
            (Type::Utility { .. }, _) | (_, Type::Utility { .. }) => self.waiting_fits(types, source, target),
            (_, Type::Union(members)) => {
                self.fits_a_member(types, source, members) || self.fits_by_discriminant(types, source, &from, target)
            }
            // `object` has the members every object has.
            (Type::NonPrimitive, Type::Object { properties, calls }) => {
                self.object_to_object(types, &[], &[], properties, calls)
            }
            (_, Type::Object { .. }) if Self::shares_nothing(types, source, target) => false,
            // A primitive, an array or a tuple fits an object type through its apparent members.
            (_, Type::Object { properties, calls }) if calls.is_empty() && has_apparent_members(&from) => {
                self.apparent_fit(types, source, properties)
            }
            (Type::Object { properties: sp, calls: sc }, Type::Object { properties: tp, calls: tc }) => {
                self.object_to_object(types, sp, sc, tp, tc) || self.fits_as_given(types, (source, sp, sc), (tp, tc))
            }
            // An interface that extends an array type is one.
            (Type::Object { properties, .. }, Type::Array { element, readonly }) => {
                held_as_array(properties, *readonly).is_some_and(|held| self.assignable(types, held, *element))
            }
            (Type::Array { .. } | Type::Tuple { .. }, Type::Array { .. } | Type::Tuple { .. }) => {
                self.arrays(types, &from, &to)
            }
            _ => self.class_values(types, (&from, source), (&to, target)),
        }
    }

    /// Whether `source` fits one of `members`. With the type itself there the others are not asked, since no value goes
    /// to them: a tuple would be noted as a list that can be written.
    fn fits_a_member(&mut self, types: &mut Interner, source: TypeId, members: &[TypeId]) -> bool {
        members.contains(&source) || members.iter().any(|member| self.assignable(types, source, *member))
    }

    /// The relation when nothing is known of one of the types yet; `None` when both are known. It fits everything, but
    /// the same property of two objects, whichever it is, only fits when the object that has it does.
    fn unknown_fits(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> Option<bool> {
        if !waits_unknown(types, source) && !waits_unknown(types, target) {
            return None;
        }
        let objects = types.objects_at_one_index(source, target);
        Some(objects.is_none_or(|(object, into)| self.assignable(types, object, into)))
    }

    /// A class value is related by its static side: its statics and its construct signature.
    fn class_values(
        &mut self,
        types: &mut Interner,
        (from, source): (&Type, TypeId),
        (to, target): (&Type, TypeId),
    ) -> bool {
        match (from, to) {
            (Type::Class(class), Type::Class(_) | Type::Object { .. }) => {
                types.class_shape(*class).is_some_and(|shape| self.assignable(types, shape, target))
            }
            (_, Type::Class(class)) => {
                types.class_shape(*class).is_some_and(|shape| self.assignable(types, source, shape))
            }
            _ => false,
        }
    }

    /// Whether `source` fits a member of an intersection. A mark with only optional properties (`string & { mark?: "id" }`)
    /// asks for none of them there.
    fn fits_part(&mut self, types: &mut Interner, source: TypeId, member: TypeId) -> bool {
        self.assignable(types, source, member) || Self::shares_nothing(types, source, member)
    }

    /// Whether a member of the intersection `from` fits `target` alone.
    fn part_fits(&mut self, types: &mut Interner, from: &Type, (to, target): (&Type, TypeId)) -> bool {
        let (Type::Intersection(members), false) = (from, matches!(to, Type::Intersection(_))) else { return false };
        members.iter().any(|member| self.assignable(types, *member, target))
    }

    /// A type parameter, or an intersection with one, where a union is expected: each member of what is known of it may
    /// fit a different member of the union, as a `T extends 1 | 2` does in `(1 & T) | (2 & T)`.
    fn fits_by_constraint(&mut self, types: &mut Interner, source: TypeId, to: &Type) -> bool {
        let parts = types.conjuncts(source);
        let is_open = parts.iter().any(|part| matches!(types.get(*part), Type::Param(_)));
        let Type::Union(choices) = to else { return false };
        if !is_open || !choices.iter().any(|choice| matches!(types.get(*choice), Type::Intersection(_))) {
            return false;
        }
        let known = types.constrained(&parts);
        types.members(known).into_iter().all(|member| {
            let one = types.intersect(&[source, member]);
            // Held against each member: against the union, the type parameter alone would be asked about again.
            one != source && choices.iter().any(|choice| self.assignable(types, one, *choice))
        })
    }

    /// An intersection none of whose members fits `target` alone: a member of a target union may take it whole, the
    /// members together may fit it, and an object type takes each of its properties from any of them.
    fn conjunction(
        &mut self,
        types: &mut Interner,
        source: TypeId,
        members: &[TypeId],
        (to, target): (&Type, TypeId),
    ) -> bool {
        if let Type::Union(choices) = to
            && choices.iter().any(|choice| self.assignable(types, source, *choice))
        {
            return true;
        }
        let known = types.constrained(members);
        if known != source && known != well_known::UNKNOWN && self.assignable(types, known, target) {
            return true;
        }
        let Type::Object { properties, calls } = to else { return false };
        let split = properties.len() + calls.len() > 1;
        split
            && properties.iter().all(|property| {
                let one = types.intern(Type::Object { properties: vec![property.clone()], calls: Vec::new() });
                self.assignable(types, source, one)
            })
            && calls.iter().all(|call| {
                let one = types.intern(Type::Object { properties: Vec::new(), calls: vec![call.clone()] });
                self.assignable(types, source, one)
            })
    }

    /// An array or a tuple where another is expected: a mutable one takes no `readonly` one, and the elements must fit.
    fn arrays(&mut self, types: &mut Interner, from: &Type, to: &Type) -> bool {
        match (from, to) {
            (Type::Array { element: se, readonly: sr }, Type::Array { element: te, readonly: tr }) => {
                (*tr || !*sr) && self.assignable(types, *se, *te)
            }
            (Type::Tuple { elements, readonly: sr, .. }, Type::Array { element, readonly: tr }) => {
                let fits = (*tr || !*sr) && elements.iter().all(|e| self.assignable(types, *e, *element));
                if fits && !*tr && !self.asking {
                    types.note_written_as_list(elements, *element);
                }
                fits
            }
            (
                Type::Tuple { elements: se, readonly: sr, shape: from },
                Type::Tuple { elements: te, readonly: tr, shape: to },
            ) => (*tr || !*sr) && self.tuples(types, (se, *from), (te, *to)),
            (Type::Array { element, readonly: sr }, Type::Tuple { elements: te, readonly: tr, shape: to }) => {
                let from = TupleShape { rest: true, ..TupleShape::default() };
                (*tr || !*sr) && self.tuples(types, (&[*element], from), (te, *to))
            }
            _ => false,
        }
    }

    /// A tuple where another is expected: it has no more elements than the target takes, at least those the target
    /// needs, and each fits the one at its place.
    fn tuples(
        &mut self,
        types: &mut Interner,
        (from, from_shape): (&[TypeId], TupleShape),
        (to, to_shape): (&[TypeId], TupleShape),
    ) -> bool {
        let ((least, most), (needed, taken)) = (from_shape.lengths(from.len()), to_shape.lengths(to.len()));
        if least < needed || taken.is_some_and(|taken| most.is_none_or(|most| most > taken)) {
            return false;
        }
        // One that every value of the target starts with is none of the rest of the other.
        if from_shape.rest && to_shape.required(to.len()) >= from.len() {
            return false;
        }
        if to_shape.ending.is_some() && !self.ends_as(types, (from, from_shape), (to, to_shape)) {
            return false;
        }
        (0..from.len().max(to.len())).all(|i| {
            match (from_shape.position(from.len(), i), to_shape.position(to.len(), i)) {
                (Some(own), Some(wanted)) => self.assignable(types, from[own], to[wanted]),
                _ => true,
            }
        })
    }

    /// A type parameter where `target` is expected: a union that has it takes it; otherwise its constraint (or
    /// `unknown`) must fit.
    fn param_fits(&mut self, types: &mut Interner, param: u32, source: TypeId, (to, target): (&Type, TypeId)) -> bool {
        if let Type::Union(members) = to
            && members.iter().any(|m| self.assignable(types, source, *m))
        {
            return true;
        }
        if !self.asking && matches!(to, Type::Array { readonly: false, .. }) {
            types.note_param_as_list(param);
        }
        let constraint = types.constraint(param).unwrap_or(well_known::UNKNOWN);
        constraint != source && self.assignable(types, constraint, target)
    }

    /// Whether the apparent members of `source` fit `properties`: it may lack an optional one, and one that it has fits.
    fn apparent_fit(&mut self, types: &mut Interner, source: TypeId, properties: &[Property]) -> bool {
        properties.iter().all(|wanted| {
            let element = (wanted.name == NUMBER_INDEX_KEY).then(|| element_type(types, source)).flatten();
            element.is_some_and(|element| self.assignable(types, element, wanted.ty))
                || match apparent_member(types, source, &wanted.name) {
                    Some(found) => self.assignable(types, found, wanted.ty),
                    None => wanted.optional,
                }
        })
    }

    /// The relation when either side is an instance of a generic type: by the arguments of two instances of one
    /// generic, otherwise by the expansion; `None` when neither side is an instance.
    fn instances(
        &mut self,
        types: &mut Interner,
        (from, source): (&Type, TypeId),
        (to, target): (&Type, TypeId),
    ) -> Option<bool> {
        // Two instances of one generic relate by their arguments; any other instance by its expansion.
        if let (Some((g, a)), Some((h, b))) = (types.reference_of(source), types.reference_of(target))
            && g == h
            && a.len() == b.len()
        {
            if a == b {
                return Some(true);
            }
            let by_arguments = self.by_variance(types, g, &a, &b);
            if by_arguments == Some(true) || by_arguments.is_some() && !types.lists_parameters(g) {
                return by_arguments;
            }
        }
        // An array, a tuple or a string is an iterable of its elements.
        if let Type::Instance { generic, args } = to
            && types.is_iterable(*generic)
            && let Some(wanted) = args.first()
        {
            let elements = match from {
                Type::Array { element, .. } => Some(vec![*element]),
                Type::Tuple { elements, .. } => Some(elements.clone()),
                Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some(vec![well_known::STRING]),
                _ => None,
            };
            if let Some(elements) = elements {
                return Some(elements.iter().all(|e| self.assignable(types, *e, *wanted)));
            }
        }
        for (ty, id) in [(from, source), (to, target)] {
            let Type::Instance { generic, .. } = ty else { continue };
            let seen = self.expanding.iter().filter(|g| *g == generic).count();
            if seen >= NESTING || self.expanding.len() >= MAX_EXPANSIONS {
                return Some(true);
            }
            let expanded = types.expand(id);
            if expanded == id {
                return Some(false);
            }
            self.expanding.push(*generic);
            let related = if id == source {
                self.assignable(types, expanded, target)
            } else {
                self.assignable(types, source, expanded)
            };
            self.expanding.pop();
            return Some(related);
        }
        None
    }

    pub(crate) fn object_to_object(
        &mut self,
        types: &mut Interner,
        source: &[Property],
        source_calls: &[Signature],
        target: &[Property],
        target_calls: &[Signature],
    ) -> bool {
        // The member that names a class takes no part in the relation of its instances.
        for wanted in target.iter().filter(|p| p.name != crate::inferred_members::CLASS) {
            if crate::intern::is_construct_key(&wanted.name) {
                let found = source.iter().find(|p| crate::intern::is_construct_key(&p.name));
                if !found.is_some_and(|found| self.constructs(types, found, wanted)) {
                    return false;
                }
                continue;
            }
            match crate::private_names::same_member(source, wanted) {
                // It is in no value, so it is no `undefined` that an optional property would refuse.
                Some(found) if found.place == Place::Absent && wanted.optional => {}
                Some(found) => {
                    if !overrides(types, source, found, wanted)
                        || (found.optional && !wanted.optional)
                        || !self.assignable(types, found.ty, wanted.ty)
                    {
                        return false;
                    }
                }
                None if self.function_has(types, source, source_calls, wanted) => {}
                None if wanted.optional || crate::private_names::is_static(target, wanted) => {}
                None if crate::intern::is_index_key(&wanted.name) => {
                    if !self.fits_index(types, source, wanted) {
                        return false;
                    }
                }
                // A member every object has (`toString`) is there without being declared.
                None => {
                    let inherited = crate::builtins::object_member(types, &wanted.name);
                    if !inherited.is_some_and(|found| self.assignable(types, found, wanted.ty)) {
                        return false;
                    }
                }
            }
        }
        if let ([source], [target]) = (source_calls, target_calls) {
            return self.signature(types, source, target);
        }
        // Among overloads the type parameters of a signature take anything, as in the official compiler.
        let [source, target] = [source_calls, target_calls].map(|calls| erased(types, calls));
        target.iter().all(|t| source.iter().any(|s| self.signature(types, s, t)))
    }

    /// Whether a function or a constructor has the member `wanted` every one has.
    fn function_has(
        &mut self,
        types: &mut Interner,
        source: &[Property],
        source_calls: &[Signature],
        wanted: &Property,
    ) -> bool {
        let constructs = source.iter().any(|p| crate::intern::is_construct_key(&p.name));
        (constructs && wanted.name == "prototype")
            || ((constructs || !source_calls.is_empty())
                && types
                    .function_member(source_calls, &wanted.name)
                    .is_some_and(|found| self.assignable(types, found, wanted.ty)))
    }

    /// Whether the properties of an object without the index signature `wanted` fit it: a string one takes every
    /// property, a numeric one those a number names, one by a template those it has, or what a string signature of the object gives.
    fn fits_index(&mut self, types: &mut Interner, source: &[Property], wanted: &Property) -> bool {
        if let Some(own) = source.iter().find(|p| p.name == STRING_INDEX_KEY) {
            return self.assignable(types, own.ty, wanted.ty);
        }
        let Some(index) = Interner::index_type(&wanted.name) else { return false };
        source.iter().all(|p| {
            let taken = match Interner::index_type(&p.name) {
                Some(own) => index == well_known::STRING || self.assignable(types, own, index),
                None => !crate::intern::is_signature_key(&p.name) && types.index_takes(index, &p.name),
            };
            !taken || self.assignable(types, p.ty, wanted.ty)
        })
    }

    /// The construct signatures of `found` where those of `wanted` are expected: an abstract class cannot stand for one
    /// `new` constructs, nor a private or protected constructor for a more visible one.
    fn constructs(&mut self, types: &mut Interner, found: &Property, wanted: &Property) -> bool {
        let is_abstract = |p: &Property| p.name == crate::intern::ABSTRACT_CONSTRUCT_KEY;
        if is_abstract(found) && !is_abstract(wanted) {
            return false;
        }
        let visible = match (found.access, wanted.access) {
            (Access::Public, _) | (Access::Protected(_), Access::Private(_)) => true,
            (Access::Protected(a), Access::Protected(b)) | (Access::Private(a), Access::Private(b)) => a == b,
            _ => false,
        };
        visible && self.assignable(types, found.ty, wanted.ty)
    }

    /// Forgets every relation decided so far: the static side of a class or the body of a generic type changed.
    pub fn forget(&mut self) {
        self.cache.clear();
        self.asked.clear();
        self.variances.clear();
    }

    /// A function of `source` where one of `target` is expected: no more parameters that a call must pass than the target has,
    /// each target parameter assignable to the source one (`strictFunctionTypes`), and the return assignable unless
    /// the target returns `void`.
    fn signature(&mut self, types: &mut Interner, source: &Signature, target: &Signature) -> bool {
        self.compare(types, source, target, Position::Value)
    }

    fn compare(&mut self, types: &mut Interner, source: &Signature, target: &Signature, position: Position) -> bool {
        // A generic source is first instantiated by what the target gives its type parameters; the target's own stand
        // for themselves.
        if !source.type_params.is_empty() && source.type_params != target.type_params {
            // The type parameters of the same method of two instances of its class take anything, as in the official
            // compiler.
            if is_same_method(types, source, target) {
                let calls = erased(types, &[source.clone(), target.clone()]);
                return self.compare(types, &calls[0], &calls[1], position);
            }
            let instantiated = self.instantiate_for(types, source, target);
            return self.compare(types, &instantiated, target, position);
        }
        let (source, target) = (&types.spread_params(source), &types.spread_params(target));
        if target.max_args().is_some_and(|max| types.least_arguments(source) > max) {
            return false;
        }
        let together = first_by_place(types, source).into_iter().chain(first_by_place(types, target)).min();
        if together.is_some_and(|from| !self.passes_by_place(types, source, target, from)) {
            return false;
        }
        let params_fit = source.params.iter().enumerate().take(together.unwrap_or(usize::MAX)).all(|(i, s)| {
            // A rest parameter of the source takes the target's rest parameter at the same position, if any.
            if s.rest {
                let opened = types.expand(s.ty);
                let Type::Array { element, .. } = *types.get(opened) else {
                    return target.params.get(i).filter(|t| t.rest).is_none_or(|t| self.assignable(types, t.ty, s.ty));
                };
                // Its elements take each parameter left of the target.
                let mut left = i..target.params.len().max(i + 1);
                return left.all(|at| {
                    param_at(types, target, at)
                        .is_none_or(|t| self.parameter(types, element, t, (target.method, position)))
                });
            }
            let own = taken_type(types, s);
            param_at(types, target, i).is_none_or(|t| self.parameter(types, own, t, (target.method, position)))
        });
        let params_fit = params_fit && self.receivers(types, source, target, position);
        if !params_fit || target.ret == well_known::VOID {
            return params_fit;
        }
        if let Some(asked) = target.predicate {
            match source.predicate {
                Some(told) => return self.predicates(types, told, asked),
                // A function that only returns a boolean tells nothing of its argument.
                None if !asked.asserts => return false,
                None => {}
            }
        }
        (position == Position::MethodCallback && self.assignable(types, target.ret, source.ret))
            || self.assignable(types, source.ret, target.ret)
    }

    /// A type predicate where another is expected: about the same thing, and telling at least as much.
    fn predicates(&mut self, types: &mut Interner, told: Predicate, asked: Predicate) -> bool {
        let is_same = told.target == asked.target && told.asserts == asked.asserts;
        is_same
            && match (told.ty, asked.ty) {
                (Some(told), Some(asked)) => self.assignable(types, told, asked),
                (told, asked) => told.is_none() && asked.is_none(),
            }
    }

    /// The `this` parameters of two signatures, when both have one, relate as one more parameter: one way, or either way
    /// for a method and for a function given to another.
    fn receivers(&mut self, types: &mut Interner, source: &Signature, target: &Signature, position: Position) -> bool {
        let (Some(from), Some(to)) = (source.this, target.this) else { return true };
        let loose = target.method || position != Position::Value;
        from == well_known::VOID || self.assignable(types, to, from) || (loose && self.assignable(types, from, to))
    }

    /// A parameter of type `source` where one of type `target` is expected. The parameters of a method fit either way,
    /// but a function given to one is compared as a function: its own parameters fit one way only, as any other type.
    fn parameter(
        &mut self,
        types: &mut Interner,
        source: TypeId,
        target: TypeId,
        (method, position): (bool, Position),
    ) -> bool {
        if source == target {
            return true;
        }
        let is_first = position == Position::Value;
        let loose = method && is_first;
        if is_first
            && let (Some(given), Some(taken)) = (callback(types, source), callback(types, target))
            && is_nullish(types, source) == is_nullish(types, target)
        {
            let position = if method { Position::MethodCallback } else { Position::Callback };
            return self.compare(types, &taken, &given, position);
        }
        self.assignable(types, target, source) || (loose && self.assignable(types, source, target))
    }
}

/// Where the signatures being compared stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Position {
    /// The value itself, or a member of it.
    Value,
    /// A parameter of a function.
    Callback,
    /// A parameter of a method.
    MethodCallback,
}

/// The signature of a type that is one function and nothing else, `null` and `undefined` aside.
pub(crate) fn callback(types: &mut Interner, ty: TypeId) -> Option<Signature> {
    let core = types.members(ty).into_iter().filter(|m| *m != well_known::NULL && *m != well_known::UNDEFINED);
    let [only] = core.collect::<Vec<_>>()[..] else { return None };
    let expanded = types.expand(only);
    match types.get(expanded) {
        Type::Object { properties, calls } if properties.is_empty() && calls.len() == 1 => calls.first().cloned(),
        _ => None,
    }
}

/// Whether `null` or `undefined` is in a type.
fn is_nullish(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).iter().any(|m| *m == well_known::NULL || *m == well_known::UNDEFINED)
}

/// What a number gives when it indexes an array, a tuple or a string.
fn element_type(types: &mut Interner, source: TypeId) -> Option<TypeId> {
    match types.get(source).clone() {
        Type::Array { element, .. } => Some(element),
        Type::Tuple { elements, .. } => Some(types.union(&elements)),
        Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some(well_known::STRING),
        _ => None,
    }
}

/// `calls` with the error type, which fits everything, in place of their own type parameters.
fn erased(types: &mut Interner, calls: &[Signature]) -> Vec<Signature> {
    let erase = |call: &Signature| {
        let map: Vec<(u32, TypeId)> = call.type_params.iter().map(|param| (*param, well_known::ERROR)).collect();
        if map.is_empty() {
            return call.clone();
        }
        types.substitute_signature(&Signature { type_params: Vec::new(), ..call.clone() }, &map)
    };
    calls.iter().map(erase).collect()
}

/// Whether two signatures are those of one method, whose type parameters the instances of its class rename.
fn is_same_method(types: &Interner, source: &Signature, target: &Signature) -> bool {
    let declared = |signature: &Signature| -> Vec<u32> {
        signature.type_params.iter().map(|param| types.declared_param(*param)).collect()
    };
    declared(source) == declared(target)
}

/// What each type parameter of a generic `source` stands for in a call through `target`: what the target's parameters
/// give it (`T` from `number`, `T[]` from `number[]`), what its return gives it otherwise, and its constraint, or
/// `unknown`, when neither does.
pub(crate) fn given_by(types: &mut Interner, source: &Signature, target: &Signature) -> Vec<(u32, TypeId)> {
    let mut map: Vec<(u32, TypeId)> = Vec::new();
    for (i, param) in source.params.iter().enumerate() {
        if let Some(given) = param_at(types, target, i) {
            infer_from(types, param.ty, given, &source.type_params, &mut map);
        }
    }
    let mut from_return = Vec::new();
    infer_from(types, source.ret, target.ret, &source.type_params, &mut from_return);
    for (param, ty) in from_return {
        if map.iter().all(|(p, _)| *p != param) {
            map.push((param, ty));
        }
    }
    for param in &source.type_params {
        if map.iter().all(|(p, _)| p != param) {
            map.push((*param, types.constraint(*param).unwrap_or(well_known::UNKNOWN)));
        }
    }
    map
}

/// Whether `ty` is worked out from types that are all known, which nothing has done yet.
fn is_unsettled(types: &Interner, ty: TypeId) -> bool {
    types.members(ty).into_iter().any(
        |member| matches!(types.get(member), Type::Utility { args, .. } if !args.iter().any(|arg| types.waits(*arg))),
    )
}

impl Relations {
    /// A generic `source` instantiated for a call through `target`. A type parameter whose constraint what the target
    /// gives it does not fit is the members of it that do, or its constraint when none does.
    fn instantiate_for(&mut self, types: &mut Interner, source: &Signature, target: &Signature) -> Signature {
        let mut map = given_by(types, source, target);
        for place in 0..map.len() {
            let (param, given) = map[place];
            let Some(constraint) = types.constraint(param) else { continue };
            let constraint = types.substitute(constraint, &map);
            if is_unsettled(types, constraint) || self.assignable(types, given, constraint) {
                continue;
            }
            let mut fitting = types.members(given);
            fitting.retain(|member| self.assignable(types, *member, constraint));
            map[place].1 = if fitting.is_empty() { constraint } else { types.union(&fitting) };
        }
        types.substitute_signature(&Signature { type_params: Vec::new(), ..source.clone() }, &map)
    }
}

/// What `given` says of the type parameters of `params` that `written` names, by structure.
fn infer_from(types: &mut Interner, written: TypeId, given: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
    match (types.get(written).clone(), types.get(given).clone()) {
        (Type::Param(param), _) if params.contains(&param) => {
            if map.iter().all(|(p, _)| *p != param) {
                map.push((param, given));
            }
        }
        (Type::Array { element: w, .. }, Type::Array { element: g, .. }) => infer_from(types, w, g, params, map),
        (Type::Instance { generic: w, args: wa }, Type::Instance { generic: g, args: ga }) if w == g => {
            for (w, g) in wa.into_iter().zip(ga) {
                infer_from(types, w, g, params, map);
            }
        }
        // A generic type read here may already be the object it stands for.
        (Type::Instance { .. }, Type::Object { .. }) | (Type::Object { .. }, Type::Instance { .. }) => {
            let (written, given) = (types.expand(written), types.expand(given));
            if matches!((types.get(written), types.get(given)), (Type::Object { .. }, Type::Object { .. })) {
                infer_from(types, written, given, params, map);
            }
        }
        (Type::Union(members), _) => infer_from_union(types, &members, given, params, map),
        (_, Type::Union(parts)) => {
            for part in parts {
                infer_from(types, written, part, params, map);
            }
        }
        (Type::Object { calls: wc, properties: wp }, Type::Object { calls: gc, properties: gp }) => {
            for wanted in wp {
                if let Some(found) = gp.iter().find(|p| p.name == wanted.name) {
                    infer_from(types, wanted.ty, found.ty, params, map);
                }
            }
            if let (Some(w), Some(g)) = (wc.first(), gc.first()) {
                let params = &params.iter().copied().filter(|p| !w.type_params.contains(p)).collect::<Vec<_>>();
                for (wp, gp) in w.params.iter().zip(&g.params) {
                    infer_from(types, wp.ty, gp.ty, params, map);
                }
                infer_from(types, w.ret, g.ret, params, map);
            }
        }
        // Two conditional types tell each other what the names they read stand for.
        (Type::Utility { name: w, args: wa }, Type::Utility { name: g, args: ga })
            if wa.len() == ga.len() && [&w, &g].iter().all(|name| crate::waiting_places::waits_at_place(name)) =>
        {
            for (w, g) in wa.into_iter().zip(ga) {
                infer_from(types, w, g, params, map);
            }
        }
        _ => {}
    }
}

/// Inference into a union: its members that name the parameters inside infer from the members of `given` of their
/// kind, and a bare parameter takes the rest.
fn infer_from_union(
    types: &mut Interner,
    members: &[TypeId],
    given: TypeId,
    params: &[u32],
    map: &mut Vec<(u32, TypeId)>,
) {
    let mut rest = types.members(given);
    rest.retain(|m| !members.contains(m));
    let bare = |types: &Interner, m: TypeId| matches!(types.get(m), Type::Param(p) if params.contains(p));
    let (open, shapes): (Vec<TypeId>, Vec<TypeId>) = members.iter().copied().partition(|m| bare(types, *m));
    for member in shapes {
        let kind = std::mem::discriminant(types.get(member));
        for part in rest.clone() {
            let same = match (types.get(member), types.get(part)) {
                (Type::Object { .. }, Type::Instance { .. }) => types.has_members_of(member, part),
                (Type::Instance { .. }, Type::Object { .. }) => types.has_members_of(part, member),
                (Type::Instance { generic: a, .. }, Type::Instance { generic: b, .. }) => a == b,
                (_, other) => std::mem::discriminant(other) == kind,
            };
            if same {
                infer_from(types, member, part, params, map);
                rest.retain(|m| *m != part);
            }
        }
    }
    let rest = types.union(&rest);
    if rest != well_known::NEVER {
        for member in open {
            infer_from(types, member, rest, params, map);
        }
    }
}

/// The type a call passes at position `index` of `signature`: its parameter there, or an element of the rest
/// parameter it falls on (the element at that place of a tuple); `None` past the last one.
fn param_at(types: &mut Interner, signature: &Signature, index: usize) -> Option<TypeId> {
    if let Some(param) = signature.params.get(index).filter(|p| !p.rest) {
        return Some(taken_type(types, param));
    }
    let rest_index = signature.params.iter().position(|p| p.rest).filter(|r| *r <= index)?;
    let rest = types.expand(signature.params[rest_index].ty);
    match types.get(rest) {
        Type::Tuple { elements, shape, .. } => {
            shape.position(elements.len(), index - rest_index).map(|position| elements[position])
        }
        Type::Array { element, .. } => Some(*element),
        _ => Some(well_known::ERROR),
    }
}

/// What a parameter takes: its type, with `undefined` when it may be left out.
fn taken_type(types: &mut Interner, param: &Parameter) -> TypeId {
    if param.optional { types.union(&[param.ty, well_known::UNDEFINED]) } else { param.ty }
}

/// The type of the place `name` of a tuple: only those that every value has are its properties.
fn sure_place(elements: &[TypeId], shape: TupleShape, name: &str) -> Option<TypeId> {
    let present = shape.required(elements.len());
    let position = name.parse::<usize>().ok().filter(|position| *position < present);
    position.map(|position| elements[position])
}

/// The type of member `name` of a primitive, an array or a tuple, as far as relations need it: `length` is a
/// number, that of a tuple the number of its elements, and the others are those the library declares.
pub(crate) fn apparent_member(types: &mut Interner, source: TypeId, name: &str) -> Option<TypeId> {
    let names: &[&str] = match types.get(source) {
        text if text.is_text() => crate::builtins::STRING_MEMBERS,
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => crate::builtins::NUMBER_MEMBERS,
        Type::Array { .. } | Type::Tuple { .. } => crate::builtins::READONLY_ARRAY_MEMBERS,
        Type::Symbol => &["description", "toString", "valueOf"],
        _ => &["toLocaleString", "toString", "valueOf"],
    };
    let is_list = matches!(types.get(source), Type::Array { .. } | Type::Tuple { .. }) || types.get(source).is_text();
    if let Type::Tuple { elements, shape, .. } = types.get(source)
        && crate::enum_constants::is_number_name(name)
    {
        return sure_place(elements, *shape, name);
    }
    if name == "length"
        && let Type::Tuple { elements, shape, .. } = types.get(source)
    {
        let (length, shape) = (elements.len(), *shape);
        return Some(types.tuple_length(length, shape));
    }
    if name == "length" && is_list {
        return Some(well_known::NUMBER);
    }
    // The declarations of a string have its members of Annex B, which only their use reports.
    if types.get(source).is_text() && crate::annex_b::is_of_string(name) {
        return Some(member_of_pages(types));
    }
    match types.get(source) {
        text if text.is_text() && matches!(name, "toString" | "valueOf") => {
            return Some(gives(types, well_known::STRING));
        }
        Type::Number | Type::NumberLiteral(_) | Type::Native(_) => return crate::builtins::number_member(types, name),
        Type::Boolean | Type::BooleanLiteral(_) => return crate::builtins::boolean_member(types, name),
        Type::BigInt | Type::BigIntLiteral(_) => return bigint_member(types, name),
        Type::Symbol => return symbol_member(types, name),
        _ => {}
    }
    if let Some(declared) = types.declared_member(source, name) {
        return Some(declared);
    }
    // The library may not be open.
    if name == "[Symbol.iterator]" && is_list {
        return Some(well_known::ERROR);
    }
    // A readonly array or tuple has none of the members that change it.
    let mutable =
        matches!(types.get(source), Type::Array { readonly: false, .. } | Type::Tuple { readonly: false, .. });
    let mutating = mutable && crate::builtins::MUTATING_ARRAY_MEMBERS.contains(&name);
    if names.contains(&name) || mutating {
        return Some(well_known::ERROR);
    }
    // Every value has the members of `Object`.
    crate::builtins::object_member(types, name)
}

/// The type of the member `name` of a `bigint`.
fn bigint_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    if name == "[Symbol.toStringTag]" {
        return Some(types.intern(Type::StringLiteral("BigInt".to_owned())));
    }
    crate::builtins::bigint_member(types, name)
}

/// The type of a member of Annex B of a string, which is a function that gives a string. What each one takes does not matter
/// here: rt lets nobody call it.
fn member_of_pages(types: &mut Interner) -> TypeId {
    let ty = types.intern(Type::Array { element: well_known::ERROR, readonly: false });
    let rest = Parameter { name: "args".to_owned(), ty, optional: false, rest: true };
    types.object(Vec::new(), vec![Signature::new(vec![rest], well_known::STRING)])
}

/// The type of a function without parameters that returns `result`.
pub(crate) fn gives(types: &mut Interner, result: TypeId) -> TypeId {
    types.object(Vec::new(), vec![Signature::new(Vec::new(), result)])
}

/// The type of the member `name` of a symbol.
fn symbol_member(types: &mut Interner, name: &str) -> Option<TypeId> {
    match name {
        "description" => Some(types.union(&[well_known::STRING, well_known::UNDEFINED])),
        "valueOf" => Some(gives(types, well_known::SYMBOL)),
        "[Symbol.toStringTag]" => Some(well_known::STRING),
        _ => crate::builtins::object_member(types, name),
    }
}

/// The type of the elements of an object that has the members of an array, those that write it too unless the array
/// is only read.
fn held_as_array(properties: &[Property], readonly: bool) -> Option<TypeId> {
    let own = |name: &str| properties.iter().find(|p| p.name == name).map(|p| p.ty);
    own(NUMBER_INDEX_KEY).filter(|_| own("concat").is_some() && (readonly || own("push").is_some()))
}

/// Whether a type waits for a type parameter and nothing is known of it, which relates it to everything.
fn waits_unknown(types: &Interner, id: TypeId) -> bool {
    matches!(types.get(id), Type::Utility { .. }) && types.bounds(id).is_none()
}

/// Whether every type of the kind of `from` fits every type of the kind of `to`.
fn fits_by_kind(from: &Type, to: &Type) -> bool {
    matches!(
        (from, to),
        (Type::Error | Type::Never, _)
            | (_, Type::Error | Type::Unknown)
            | (Type::Undefined, Type::Void)
            | (Type::BooleanLiteral(_), Type::Boolean)
            | (Type::NumberLiteral(_), Type::Number)
            | (Type::BigIntLiteral(_), Type::BigInt)
            | (Type::StringLiteral(_) | Type::Template { .. }, Type::String)
            | (Type::Object { .. } | Type::Array { .. } | Type::Tuple { .. } | Type::Class(_), Type::NonPrimitive)
    )
}

/// Whether a type fits an object type through the members its values have: a primitive, an array or a tuple.
fn has_apparent_members(ty: &Type) -> bool {
    matches!(
        ty,
        Type::String
            | Type::Template { .. }
            | Type::StringLiteral(_)
            | Type::Number
            | Type::Native(_)
            | Type::NumberLiteral(_)
            | Type::Boolean
            | Type::BooleanLiteral(_)
            | Type::BigInt
            | Type::BigIntLiteral(_)
            | Type::Symbol
            | Type::Array { .. }
            | Type::Tuple { .. }
    )
}

/// Whether the member `found` of an object with the properties `source` may stand for `wanted`. A private or protected
/// member makes its type nominal: a private one only stands for itself, and a protected one for itself and for what the
/// classes that extend its own put in its place.
fn overrides(types: &Interner, source: &[Property], found: &Property, wanted: &Property) -> bool {
    let (Access::Protected(owner), Access::Public | Access::Protected(_)) = (wanted.access, found.access) else {
        return found.access == wanted.access;
    };
    let class = source.iter().find(|p| p.name == crate::inferred_members::CLASS).map(|tag| types.get(tag.ty));
    found.access == wanted.access || matches!(class, Some(Type::NumberLiteral(bits)) if types.derives(*bits, owner))
}
