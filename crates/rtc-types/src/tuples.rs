//! Tuples (007 FR-001, FR-002): their optional elements and their rest element, and how the elements of one stand for
//! the parameters of a function whose rest parameter has a tuple type.

use rtc_swc::ast::{ArrayLit, Expr, Pat, TsTupleElement, TsTupleType, TsType};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};
use crate::spread_tuples::ElementKind;

/// Which elements of a tuple a value may leave out. The elements that may be left out come after the others, and the
/// type of each takes `undefined`; the rest element, whose type is that of one of its values, is the last one. With
/// elements after it, its type is that of any of the values from it on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TupleShape {
    /// How many elements before the rest element may be left out.
    pub optional: usize,
    /// Whether the last element stands for any number of them.
    pub rest: bool,
    /// What the values end with, after those of the rest element.
    pub ending: Option<Ending>,
}

/// The elements of a tuple from its rest element on: `...string[], number`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ending {
    /// How many there are after the rest element.
    pub count: usize,
    /// A tuple of the type of one value of the rest element and of those after it.
    pub types: TypeId,
}

impl TupleShape {
    /// Whether every value has exactly the elements the type names.
    #[must_use]
    pub fn is_fixed(self) -> bool {
        self == TupleShape::default()
    }

    /// How many elements a value of a tuple of `length` types has at least, and at most unless it ends in a rest.
    #[must_use]
    pub fn lengths(self, length: usize) -> (usize, Option<usize>) {
        let after = self.ending.map_or(0, |ending| ending.count);
        (self.required(length) + after, (!self.rest).then_some(length))
    }

    /// How many of `length` types are of elements that every value starts with.
    #[must_use]
    pub fn required(self, length: usize) -> usize {
        length - usize::from(self.rest) - self.optional
    }

    /// The shape with what its values end with given by `of`, from what it was.
    #[must_use]
    pub fn with_ending(self, of: impl FnOnce(TypeId) -> TypeId) -> Self {
        Self { ending: self.ending.map(|ending| Ending { types: of(ending.types), ..ending }), ..self }
    }

    /// The position among `length` types of the one that element `index` of a value has.
    #[must_use]
    pub fn position(self, length: usize, index: usize) -> Option<usize> {
        if index < length { Some(index) } else { self.rest.then(|| length - 1) }
    }
}

impl Interner {
    /// The tuple of `elements`; one with a rest element alone is an array.
    pub fn tuple(&mut self, elements: Vec<TypeId>, readonly: bool, shape: TupleShape) -> TypeId {
        match elements.as_slice() {
            [element] if shape.rest && shape.ending.is_none() => {
                self.intern(Type::Array { element: *element, readonly })
            }
            _ => self.intern(Type::Tuple { elements, readonly, shape }),
        }
    }

    /// The tuple of the elements `named`, some of which `shape` says may be left out, and of `ending`: one value of its
    /// rest element and the elements after it.
    pub(crate) fn tuple_with_ending(
        &mut self,
        (mut named, readonly): (Vec<TypeId>, bool),
        shape: TupleShape,
        ending: Vec<TypeId>,
    ) -> TypeId {
        let count = ending.len() - 1;
        named.push(self.union(&ending));
        let ending = (count > 0).then(|| Ending {
            count,
            types: self.intern(Type::Tuple { elements: ending, readonly: false, shape: TupleShape::default() }),
        });
        self.tuple(named, readonly, TupleShape { rest: true, ending, ..shape })
    }

    /// The types of the values a tuple of the shape `shape` ends with: that of its rest element and those after it.
    pub(crate) fn ending(&self, shape: TupleShape) -> Vec<TypeId> {
        match shape.ending.map(|ending| self.get(ending.types)) {
            Some(Type::Tuple { elements, .. }) => elements.clone(),
            _ => Vec::new(),
        }
    }

    /// The tuple of the elements of another from `start` on.
    pub fn tuple_from(&mut self, elements: &[TypeId], shape: TupleShape, start: usize) -> TypeId {
        let length = elements.len();
        let before_rest = length - usize::from(shape.rest);
        // One of the elements left out may be one of those after the rest.
        let ending = shape.ending.filter(|_| start <= before_rest);
        let start = start.min(before_rest);
        let left = TupleShape { optional: shape.optional.min(before_rest - start), ending, ..shape };
        self.tuple(elements[start..].to_vec(), false, left)
    }

    /// The type of the `length` of a tuple: the literals of the lengths its values may have.
    pub(crate) fn tuple_length(&mut self, length: usize, shape: TupleShape) -> TypeId {
        let (least, Some(most)) = shape.lengths(length) else { return well_known::NUMBER };
        let literal = |types: &mut Self, n: usize| match u32::try_from(n) {
            Ok(n) => types.intern(Type::NumberLiteral(f64::from(n).to_bits())),
            Err(_) => well_known::NUMBER,
        };
        let lengths: Vec<TypeId> = (least..=most).map(|n| literal(self, n)).collect();
        self.union(&lengths)
    }

    /// The tuple the values given for `params` make.
    pub(crate) fn tuple_of_params(&mut self, params: &[Parameter]) -> TypeId {
        let mut elements = Vec::new();
        let mut shape = TupleShape::default();
        for param in params {
            if param.rest {
                let rest = self.expand(param.ty);
                if let Type::Tuple { shape: TupleShape { ending: Some(ending), .. }, .. } = *self.get(rest) {
                    let ending = TupleShape { ending: Some(ending), ..shape };
                    let types = self.ending(ending);
                    return self.tuple_with_ending((elements, false), shape, types);
                }
                // A rest of a type that is no array has elements of no known type.
                elements.push(match self.get(rest) {
                    Type::Array { element, .. } => *element,
                    _ => well_known::ERROR,
                });
                shape.rest = true;
            } else if param.optional {
                elements.push(self.union(&[param.ty, well_known::UNDEFINED]));
                shape.optional += 1;
            } else {
                elements.push(param.ty);
            }
        }
        self.tuple(elements, false, shape)
    }

    /// `Partial` or, without `partial`, `Required` of an array or a tuple; none for any other type.
    pub(crate) fn list_with_optional(&mut self, list: TypeId, partial: bool) -> Option<TypeId> {
        let or_undefined = |types: &mut Self, ty: TypeId| types.union(&[ty, well_known::UNDEFINED]);
        match self.get(list).clone() {
            Type::Array { element, readonly } => {
                let element = if partial { or_undefined(self, element) } else { self.without_undefined(element) };
                Some(self.intern(Type::Array { element, readonly }))
            }
            Type::Tuple { mut elements, readonly, shape } => {
                let named = elements.len() - usize::from(shape.rest);
                let required = shape.required(elements.len());
                for (place, element) in elements.iter_mut().enumerate() {
                    if partial {
                        *element = or_undefined(self, *element);
                    } else if (required..named).contains(&place) {
                        *element = self.without_undefined(*element);
                    }
                }
                // With elements that may be left out before them, those after the rest element are of the rest too.
                let ending = shape.ending.filter(|_| !partial);
                let optional = if partial { named } else { 0 };
                Some(self.tuple(elements, readonly, TupleShape { optional, ending, ..shape }))
            }
            _ => None,
        }
    }

    /// `signature` with a rest parameter of a tuple type replaced by one parameter for each element, as a call and
    /// another signature see it.
    pub(crate) fn spread_params(&mut self, signature: &Signature) -> Signature {
        let mut spread = signature.clone();
        let Some(rest) = spread.params.last().filter(|p| p.rest).cloned() else { return spread };
        let opened = self.expand(rest.ty);
        let Type::Tuple { elements, shape, .. } = self.get(opened).clone() else { return spread };
        spread.params.pop();
        let least = shape.required(elements.len());
        for (i, ty) in elements.iter().copied().enumerate() {
            let is_rest = shape.rest && i == least + shape.optional;
            let ty = if is_rest { self.tuple_from(&elements, shape, i) } else { ty };
            let name = format!("{}_{i}", rest.name);
            let optional = i >= least && !is_rest;
            spread.params.push(Parameter { name, ty, optional, rest: is_rest });
        }
        spread
    }
}

impl Checker {
    /// The type of a tuple type; the error type for one that spreads what is no list.
    pub(crate) fn tuple_type(&mut self, tuple: &TsTupleType) -> TypeId {
        let mut elements = Vec::new();
        for element in &tuple.elem_types {
            let (kind, ty) = element_kind(element);
            elements.push((kind, self.resolve(ty)));
        }
        if !self.reads_again() {
            self.check_order(tuple, &elements);
        }
        self.tuple_of(&elements)
    }

    /// The first element of a tuple type that cannot follow those before it, or that spreads what is no list.
    fn check_order(&mut self, tuple: &TsTupleType, elements: &[(ElementKind, TypeId)]) {
        let (mut after_rest, mut after_optional) = (false, false);
        for (element, (kind, ty)) in tuple.elem_types.iter().zip(elements) {
            let ty = self.opened(*ty);
            let is_rest = *kind == ElementKind::Spread
                && match self.types.get(ty) {
                    Type::Array { .. } => true,
                    Type::Tuple { shape, .. } => shape.rest,
                    _ => false,
                };
            let wrong = match kind {
                ElementKind::Spread if !self.may_be_list(ty) => (2574, "A rest element type must be an array type."),
                ElementKind::Spread if after_rest && is_rest => {
                    (1265, "A rest element cannot follow another rest element.")
                }
                ElementKind::Optional if after_rest => (1266, "An optional element cannot follow a rest element."),
                ElementKind::Required if after_optional => {
                    (1257, "A required element cannot follow an optional element.")
                }
                _ => {
                    after_rest |= is_rest;
                    after_optional |= *kind == ElementKind::Optional;
                    continue;
                }
            };
            return self.report_official(wrong.0, element.span, wrong.1.to_owned());
        }
    }

    /// Whether a tuple type may spread `ty`: a list, or a type parameter or another type that waits for one.
    fn may_be_list(&mut self, ty: TypeId) -> bool {
        if self.types.waits(ty) && !matches!(self.types.get(ty), Type::Param(_)) {
            return true;
        }
        let list = self.types.intern(Type::Array { element: well_known::ERROR, readonly: true });
        self.assignable(ty, list)
    }

    /// The type that element `index` of a value of a tuple has where it is read; none past the end.
    pub(crate) fn tuple_element(&mut self, elements: &[TypeId], shape: TupleShape, index: usize) -> Option<TypeId> {
        let position = shape.position(elements.len(), index)?;
        let ty = elements[position];
        // An element of the rest may not be there (`noUncheckedIndexedAccess`).
        let is_rest = shape.rest && position + 1 == elements.len() && index >= shape.lengths(elements.len()).0;
        Some(if is_rest { self.types.union(&[ty, well_known::UNDEFINED]) } else { ty })
    }

    /// Records the tuples that the array literal `expr` lists as the one that an iterable of type `target` gives, which
    /// `expr` fits: `[[1, "a"], ["b", "c"]]` where an `Iterable<[number | string, string]>` is expected has tuples of
    /// that one type. Their own types would have been two.
    pub(crate) fn record_iterated_tuples(&mut self, expr: &Expr, target: TypeId) {
        let Expr::Array(array) = unparenthesized(expr) else { return };
        let mut elements = Vec::new();
        for member in self.types.members(target) {
            let opened = self.types.expand(member);
            if !matches!(self.types.get(opened), Type::Array { .. } | Type::Tuple { .. } | Type::Null | Type::Undefined)
            {
                elements.extend(self.iterated(member));
            }
        }
        let [element] = elements[..] else { return };
        let opened = self.types.expand(element);
        let Type::Tuple { elements, shape, .. } = self.types.get(opened).clone() else { return };
        let items: Vec<&Expr> = array.elems.iter().flatten().map(|item| &*item.expr).collect();
        let is_one =
            |item: &&Expr| matches!(unparenthesized(item), Expr::Array(tuple) if is_plain(tuple, elements.len()));
        if !shape.is_fixed() || array.elems.iter().flatten().any(|i| i.spread.is_some()) || !items.iter().all(is_one) {
            return;
        }
        let list = self.types.intern(Type::Array { element: opened, readonly: false });
        self.record_literal(expr, list);
    }

    /// Records the array literal `expr`, and the ones it has inside, as what a value of type `target` has there. Any
    /// other expression keeps its type.
    fn record_literal(&mut self, expr: &Expr, target: TypeId) {
        let Expr::Array(array) = unparenthesized(expr) else { return };
        let opened = self.types.expand(target);
        let count = array.elems.len();
        let elements = match self.types.get(opened).clone() {
            Type::Tuple { elements, shape, .. } if shape.is_fixed() && is_plain(array, elements.len()) => elements,
            Type::Array { element, .. } if is_plain(array, count) => vec![element; count],
            _ => return self.record_iterated_tuples(expr, target),
        };
        self.ir.expression(self.file, expr, opened);
        self.ir.expression(self.file, unparenthesized(expr), opened);
        for (item, element) in array.elems.iter().flatten().zip(elements) {
            self.record_literal(&item.expr, element);
        }
    }
}

/// Whether `literal` writes each of `count` elements.
fn is_plain(literal: &ArrayLit, count: usize) -> bool {
    literal.elems.len() == count && literal.elems.iter().all(|e| e.as_ref().is_some_and(|e| e.spread.is_none()))
}

/// How `element` is written, with its type: `T`, `T?` or `name?: T`, `...T` or `...name: T`.
pub(crate) fn element_kind(element: &TsTupleElement) -> (ElementKind, &TsType) {
    match (element.ty.as_ref(), &element.label) {
        (TsType::TsRestType(rest), _) => (ElementKind::Spread, &rest.type_ann),
        (ty, Some(Pat::Rest(_))) => (ElementKind::Spread, ty),
        (TsType::TsOptionalType(optional), _) => (ElementKind::Optional, &optional.type_ann),
        (ty, Some(Pat::Ident(name))) if name.id.optional => (ElementKind::Optional, ty),
        (ty, _) => (ElementKind::Required, ty),
    }
}
