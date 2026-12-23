//! Tuples (007 FR-001, FR-002): their optional elements and their rest element, and how the elements of one stand for
//! the parameters of a function whose rest parameter has a tuple type.

use rtc_swc::ast::{ArrayLit, Expr, Pat, TsTupleElement, TsTupleType, TsType};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::intern::{Interner, Parameter, Signature, Type, TypeId, well_known};

/// Which elements of a tuple a value may leave out. The elements that may be left out come after the others, and the
/// type of each takes `undefined`; the rest element, whose type is that of one of its values, is the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TupleShape {
    /// How many elements before the rest element may be left out.
    pub optional: usize,
    /// Whether the last element stands for any number of them.
    pub rest: bool,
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
        let named = length - usize::from(self.rest);
        (named - self.optional, (!self.rest).then_some(named))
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
            [element] if shape.rest => self.intern(Type::Array { element: *element, readonly }),
            _ => self.intern(Type::Tuple { elements, readonly, shape }),
        }
    }

    /// The tuple of the elements of another from `start` on.
    pub fn tuple_from(&mut self, elements: &[TypeId], shape: TupleShape, start: usize) -> TypeId {
        let length = elements.len();
        let start = start.min(length - usize::from(shape.rest));
        let named = length - usize::from(shape.rest) - start;
        let left = TupleShape { optional: shape.optional.min(named), rest: shape.rest };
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

    /// `signature` with a rest parameter of a tuple type replaced by one parameter for each element, as a call and
    /// another signature see it.
    pub(crate) fn spread_params(&mut self, signature: &Signature) -> Signature {
        let mut spread = signature.clone();
        let Some(rest) = spread.params.last().filter(|p| p.rest).cloned() else { return spread };
        let opened = self.expand(rest.ty);
        let Type::Tuple { elements, shape, .. } = self.get(opened).clone() else { return spread };
        spread.params.pop();
        let (least, _) = shape.lengths(elements.len());
        for (i, ty) in elements.into_iter().enumerate() {
            let is_rest = shape.rest && i == least + shape.optional;
            let ty = if is_rest { self.intern(Type::Array { element: ty, readonly: false }) } else { ty };
            let name = format!("{}_{i}", rest.name);
            let optional = i >= least && !is_rest;
            spread.params.push(Parameter { name, ty, optional, rest: is_rest });
        }
        spread
    }
}

impl Checker {
    /// The type of a tuple type; the error type for one whose rest is not at its end or has no known elements.
    pub(crate) fn tuple_type(&mut self, tuple: &TsTupleType) -> TypeId {
        let mut elements = Vec::new();
        let mut shape = TupleShape::default();
        for (i, element) in tuple.elem_types.iter().enumerate() {
            let (kind, ty) = element_kind(element);
            let ty = self.resolve(ty);
            match kind {
                ElementKind::Required => elements.push(ty),
                ElementKind::Optional => {
                    elements.push(self.types.union(&[ty, well_known::UNDEFINED]));
                    shape.optional += 1;
                }
                ElementKind::Rest => {
                    let opened = self.types.expand(ty);
                    match self.types.get(opened).clone() {
                        Type::Array { element, .. } if i + 1 == tuple.elem_types.len() => {
                            elements.push(element);
                            shape.rest = true;
                        }
                        Type::Tuple { elements: spread, shape: inner, .. }
                            if inner.is_fixed() || i + 1 == tuple.elem_types.len() =>
                        {
                            elements.extend(spread);
                            shape = TupleShape { optional: shape.optional + inner.optional, rest: inner.rest };
                        }
                        _ => return well_known::ERROR,
                    }
                }
            }
        }
        self.types.tuple(elements, false, shape)
    }

    /// The type that element `index` of a value of a tuple has where it is read; none past the end.
    pub(crate) fn tuple_element(&mut self, elements: &[TypeId], shape: TupleShape, index: usize) -> Option<TypeId> {
        let position = shape.position(elements.len(), index)?;
        let ty = elements[position];
        // An element of the rest may not be there (`noUncheckedIndexedAccess`).
        let is_rest = shape.rest && position + 1 == elements.len();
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

/// How an element of a tuple type is written.
enum ElementKind {
    Required,
    Optional,
    Rest,
}

/// How `element` is written, with its type: `T`, `T?` or `name?: T`, `...T` or `...name: T`.
fn element_kind(element: &TsTupleElement) -> (ElementKind, &TsType) {
    match (element.ty.as_ref(), &element.label) {
        (TsType::TsRestType(rest), _) => (ElementKind::Rest, &rest.type_ann),
        (ty, Some(Pat::Rest(_))) => (ElementKind::Rest, ty),
        (TsType::TsOptionalType(optional), _) => (ElementKind::Optional, &optional.type_ann),
        (ty, Some(Pat::Ident(name))) if name.id.optional => (ElementKind::Optional, ty),
        (ty, _) => (ElementKind::Required, ty),
    }
}
