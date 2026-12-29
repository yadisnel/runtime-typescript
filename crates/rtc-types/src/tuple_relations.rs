//! Which tuples fit those with elements after their rest element, `[...string[], number]` (007 FR-002), also as the type
//! of a rest parameter.

use crate::intern::{Interner, Signature, Type, TypeId, well_known};
use crate::relate::Relations;
use crate::tuples::TupleShape;

/// The position of the rest parameter of `signature` when the type of each argument it takes depends on how many there
/// are.
pub(crate) fn first_by_place(types: &mut Interner, signature: &Signature) -> Option<usize> {
    let at = signature.params.len().checked_sub(1).filter(|at| signature.params[*at].rest)?;
    let list = types.expand(signature.params[at].ty);
    matches!(types.get(list), Type::Tuple { shape, .. } if shape.ending.is_some()).then_some(at)
}

impl Relations {
    /// Whether `source` takes from its parameter `from` on all that `target` does, one of which takes them by place.
    pub(crate) fn passes_by_place(
        &mut self,
        types: &mut Interner,
        source: &Signature,
        target: &Signature,
        from: usize,
    ) -> bool {
        if source.params.len() <= from {
            return true;
        }
        let is_any = |types: &mut Interner, side: &Signature| {
            let rest = side.params.last().filter(|param| param.rest).map(|param| types.expand(param.ty));
            let list = Type::Array { element: well_known::ERROR, readonly: false };
            rest.is_some_and(|rest| rest == well_known::ERROR || *types.get(rest) == list)
        };
        if is_any(types, source) || is_any(types, target) {
            return true;
        }
        let [taken, given] = [source, target].map(|side| match side.params.get(from..).unwrap_or_default() {
            [only] if only.rest => only.ty,
            left => types.tuple_of_params(left),
        });
        self.assignable(types, given, taken)
    }

    /// Whether a tuple ends as another that has elements after its rest element: with one for each of them, after others
    /// that fit the rest.
    pub(crate) fn ends_as(
        &mut self,
        types: &mut Interner,
        (from, from_shape): (&[TypeId], TupleShape),
        (to, to_shape): (&[TypeId], TupleShape),
    ) -> bool {
        let wanted = types.ending(to_shape);
        let Some((rest, last)) = wanted.split_first() else { return true };
        let (named, own) =
            if from_shape.rest { (&from[..from.len() - 1], types.ending(from_shape)) } else { (from, Vec::new()) };
        // Those after its rest element, or without one all of them.
        let (open, own) = match own.split_first() {
            Some((open, after)) => (Some(*open), after.to_vec()),
            None if from_shape.is_fixed() => (None, named.to_vec()),
            None => return false,
        };
        let Some(at) = own.len().checked_sub(last.len()) else { return false };
        let taken = to.len() - 1;
        let is_after = open.is_some();
        let left = named.iter().skip(taken).filter(|_| is_after).chain(open.iter());
        let left = left.chain(own[..at].iter().skip(if is_after { 0 } else { taken }));
        left.copied().all(|ty| self.assignable(types, ty, *rest))
            && own[at..].iter().zip(last).all(|(own, wanted)| self.assignable(types, *own, *wanted))
    }
}
