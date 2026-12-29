//! Tuples that spread a type parameter (007 FR-001): `[...T, 1]` waits for the type of `T`, with the kind of each of
//! its elements in the name it waits under.

use rtc_swc::ast::ArrayLit;

use crate::binder::Checker;
use crate::indexed_types::Bounds;
use crate::intern::{Type, TypeId, well_known};
use crate::tuples::TupleShape;

/// What the names of these types start with, which no program can spell. Then comes a letter for each element.
const SPREAD_TUPLE: &str = "{tuple}";

/// How an element of a tuple type is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElementKind {
    Required,
    Optional,
    /// `...T`: the elements of a list, or of a type parameter that stands for one.
    Spread,
}

impl ElementKind {
    fn letter(self) -> char {
        match self {
            Self::Required => 'r',
            Self::Optional => 'o',
            Self::Spread => 's',
        }
    }

    /// An element of type `shown` as it is written in a tuple type.
    pub(crate) fn written(self, shown: &str) -> String {
        match self {
            Self::Required => shown.to_owned(),
            Self::Optional => format!("{shown}?"),
            Self::Spread => format!("...{shown}"),
        }
    }

    fn of(letter: char) -> Self {
        match letter {
            'o' => Self::Optional,
            's' => Self::Spread,
            _ => Self::Required,
        }
    }
}

/// The kinds of the elements of the tuple that waits under `name`; none for another type.
pub(crate) fn spread_kinds(name: &str) -> Option<Vec<ElementKind>> {
    name.strip_prefix(SPREAD_TUPLE).map(|letters| letters.chars().map(ElementKind::of).collect())
}

impl Checker {
    /// The tuple of `elements`. One that spreads a type that waits does so too, and `[...T]` alone is `T`.
    pub(crate) fn tuple_of(&mut self, elements: &[(ElementKind, TypeId)]) -> TypeId {
        let Some(elements) = self.flat_elements(elements) else { return well_known::ERROR };
        let waits = |(kind, ty): &(ElementKind, TypeId)| *kind == ElementKind::Spread && self.is_unknown_list(*ty);
        if !elements.iter().any(waits) {
            return self.known_tuple(&elements);
        }
        if let [(_, only)] = elements[..] {
            return only;
        }
        let letters: String = elements.iter().map(|(kind, _)| kind.letter()).collect();
        let args = elements.into_iter().map(|(_, ty)| ty).collect();
        let ty = self.types.intern(Type::Utility { name: format!("{SPREAD_TUPLE}{letters}"), args });
        self.note_waiting(ty);
        ty
    }

    /// `elements` with those of each tuple that is spread in its place; none when one spreads what is no list.
    fn flat_elements(&mut self, elements: &[(ElementKind, TypeId)]) -> Option<Vec<(ElementKind, TypeId)>> {
        let mut flat = Vec::new();
        for (kind, ty) in elements {
            if *kind != ElementKind::Spread {
                flat.push((*kind, *ty));
                continue;
            }
            let opened = self.opened(*ty);
            match self.types.get(opened).clone() {
                Type::Tuple { elements: inner, shape, .. } => {
                    let named = inner.len() - usize::from(shape.rest);
                    for (i, ty) in inner.into_iter().enumerate() {
                        flat.push(match i {
                            _ if i == named && shape.ending.is_some() => break,
                            _ if i == named => {
                                (ElementKind::Spread, self.types.intern(Type::Array { element: ty, readonly: false }))
                            }
                            _ if i + shape.optional >= named => (ElementKind::Optional, ty),
                            _ => (ElementKind::Required, ty),
                        });
                    }
                    flat.extend(self.elements_from_rest(shape));
                }
                Type::Utility { name, args } if spread_kinds(&name).is_some() => {
                    flat.extend(spread_kinds(&name)?.into_iter().zip(args));
                }
                Type::Array { .. } => flat.push((*kind, opened)),
                _ if self.is_unknown_list(opened) => flat.push((*kind, opened)),
                _ if self.is_unknown_list(*ty) => flat.push((*kind, *ty)),
                _ => return None,
            }
        }
        Some(flat)
    }

    /// Whether which list `ty` is waits for a type parameter: it is one, or a generic type given one.
    fn is_unknown_list(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            Type::Array { .. } | Type::Tuple { .. } => false,
            Type::Instance { .. } => self.types.mentions_param(ty),
            _ => ty != well_known::ERROR && self.types.waits(ty),
        }
    }

    /// The rest element of a tuple of the shape `shape` and those after it; none when none is after it.
    fn elements_from_rest(&mut self, shape: TupleShape) -> Vec<(ElementKind, TypeId)> {
        let Some(ending) = shape.ending else { return Vec::new() };
        let Type::Tuple { elements, .. } = self.types.get(ending.types).clone() else { return Vec::new() };
        let mut types = elements.into_iter();
        let rest = types.next().map(|element| self.types.intern(Type::Array { element, readonly: false }));
        let rest = rest.map(|list| (ElementKind::Spread, list));
        rest.into_iter().chain(types.map(|ty| (ElementKind::Required, ty))).collect()
    }

    /// The tuple of `elements`, all known. Its rest element goes from the first list to the last one or to the last that
    /// may be left out.
    fn known_tuple(&mut self, elements: &[(ElementKind, TypeId)]) -> TypeId {
        let rest = elements.iter().position(|(kind, _)| *kind == ElementKind::Spread);
        let (named, from_rest) = elements.split_at(rest.unwrap_or(elements.len()));
        let mut shape = TupleShape::default();
        let mut types = Vec::new();
        for (kind, ty) in named {
            let is_optional = *kind == ElementKind::Optional;
            shape.optional += usize::from(is_optional);
            types.push(if is_optional { self.types.union(&[*ty, well_known::UNDEFINED]) } else { *ty });
        }
        let Some(last) = from_rest.iter().rposition(|(kind, _)| *kind != ElementKind::Required) else {
            return self.types.tuple(types, false, shape);
        };
        let (open, after) = from_rest.split_at(last + 1);
        let each: Vec<TypeId> = open
            .iter()
            .map(|(kind, ty)| if *kind == ElementKind::Spread { self.element_of(*ty) } else { *ty })
            .collect();
        let mut ending = vec![self.types.union(&each)];
        ending.extend(after.iter().map(|(_, ty)| *ty));
        self.types.tuple_with_ending((types, false), shape, ending)
    }

    /// What is known of the tuple that waits under `name`: that of the constraints of what it spreads.
    pub(crate) fn spread_tuple_bounds(&mut self, name: &str, args: &[TypeId]) -> Bounds {
        let kinds = spread_kinds(name).unwrap_or_default();
        let mut elements = Vec::new();
        for (kind, ty) in kinds.into_iter().zip(args) {
            let known = if kind == ElementKind::Spread { self.constraint_of(*ty) } else { *ty };
            let is_list = matches!(self.types.get(known), Type::Array { .. } | Type::Tuple { .. });
            let list = Type::Array { element: well_known::UNKNOWN, readonly: false };
            let known = if kind == ElementKind::Spread && !is_list { self.types.intern(list) } else { known };
            elements.push((kind, known));
        }
        Bounds { read: self.tuple_of(&elements), write: well_known::NEVER }
    }

    /// Inference into a tuple that waits from the list `source`: the elements before and after the only type it spreads
    /// one by one, and what is between them to that.
    pub(crate) fn infer_spread_tuple(
        &mut self,
        (kinds, args): (&[ElementKind], &[TypeId]),
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        let Some(from) = self.flat_elements(&[(ElementKind::Spread, source)]) else { return };
        if from.iter().map(|(kind, _)| *kind).eq(kinds.iter().copied()) {
            return args.iter().zip(from).for_each(|(arg, (_, ty))| self.infer(*arg, ty, params, map));
        }
        let mut spreads = kinds.iter().enumerate().filter(|(_, kind)| **kind == ElementKind::Spread).map(|(i, _)| i);
        let (Some(at), None) = (spreads.next(), spreads.next()) else { return };
        let after = kinds.len() - at - 1;
        let is_known = |part: &[(ElementKind, TypeId)]| part.iter().all(|(kind, _)| *kind != ElementKind::Spread);
        if from.len() < at + after || !is_known(&from[..at]) || !is_known(&from[from.len() - after..]) {
            return;
        }
        let (before, left) = from.split_at(at);
        let (middle, last) = left.split_at(left.len() - after);
        for (arg, (_, ty)) in args[..at].iter().zip(before).chain(args[at + 1..].iter().zip(last)) {
            self.infer(*arg, *ty, params, map);
        }
        let middle = self.tuple_of(middle);
        self.infer(args[at], middle, params, map);
    }

    /// What the tuple that waits under `name` asks of an element: any of those it writes beside what it spreads.
    pub(crate) fn written_in_spread(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        let kinds = spread_kinds(name)?;
        let written: Vec<TypeId> =
            kinds.iter().zip(args).filter(|(kind, _)| **kind != ElementKind::Spread).map(|(_, ty)| *ty).collect();
        (!written.is_empty()).then(|| self.types.union(&written))
    }

    /// Inference from `source` into the tuple `target`, which has elements after its rest element.
    pub(crate) fn infer_ending(
        &mut self,
        target: TypeId,
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        let Some(elements) = self.flat_elements(&[(ElementKind::Spread, target)]) else { return };
        let (kinds, args): (Vec<ElementKind>, Vec<TypeId>) = elements.into_iter().unzip();
        self.infer_spread_tuple((&kinds, &args), source, params, map);
    }

    /// The tuple that waits under `name`, read again with the types `args` of its elements.
    pub(crate) fn spread_tuple_again(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        let kinds = spread_kinds(name).unwrap_or_default();
        let elements: Vec<(ElementKind, TypeId)> = kinds.into_iter().zip(args.iter().copied()).collect();
        self.tuple_of(&elements)
    }

    /// Whether `ty` is a tuple that waits for what it spreads.
    pub(crate) fn is_spread_tuple(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Utility { name, .. } if spread_kinds(name).is_some())
    }

    /// The type of the array literal `array`, already checked, when it spreads a type parameter where a tuple is
    /// expected: a tuple that waits too. `types` are those of the elements it writes, in order.
    pub(crate) fn literal_that_spreads(
        &mut self,
        array: &ArrayLit,
        types: &[TypeId],
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let expected = self.types.expand(expected?);
        let takes_tuple = |c: &Self, ty: TypeId| c.is_spread_tuple(ty) || matches!(c.types.get(ty), Type::Tuple { .. });
        if !self.types.members(expected).into_iter().any(|member| takes_tuple(self, member)) {
            return None;
        }
        let mut written = types.iter().copied();
        let mut elements = Vec::new();
        for element in array.elems.iter().flatten() {
            elements.push(if element.spread.is_some() {
                (ElementKind::Spread, self.ir.type_of(self.file, &element.expr)?)
            } else {
                (ElementKind::Required, written.next()?)
            });
        }
        let waits = elements.iter().any(|(kind, ty)| *kind == ElementKind::Spread && self.types.waits(*ty));
        // A list with elements after it.
        let is_open = |c: &mut Self, ty: TypeId| c.tuple_elements(ty).is_none();
        let first = elements.iter().position(|(kind, ty)| *kind == ElementKind::Spread && is_open(self, *ty));
        if !waits && first.is_none_or(|first| first + 1 == elements.len()) {
            return None;
        }
        Some(self.tuple_of(&elements)).filter(|ty| *ty != well_known::ERROR)
    }
}
