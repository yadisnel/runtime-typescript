//! The calls of a member of an array, a string or another value of the library whose receiver may also be some other
//! object: `(string | string[] | Box).includes(x)`. The call stays as it is written, and the program keeps
//! the function that it runs for each kind of receiver.

use rtc_swc::ast::{Expr, ExprOrSpread};
use rtc_swc::common::Span;

use crate::intern::{Interner, Type, TypeId, well_known};
use crate::ir::SymbolId;
use crate::lang::Calls;
use crate::lang_receivers::{present, receiver};

/// What a call of a member runs when its receiver is of one type.
#[derive(Clone, Debug)]
pub struct KindCall {
    /// The type of the receiver, which is the first argument.
    pub receiver: TypeId,
    /// The function; none for the `push` of an array, which the translation writes.
    pub symbol: Option<SymbolId>,
    /// Its type arguments.
    pub arguments: Vec<TypeId>,
}

/// The member of an array that no function of `std/lang/` has.
pub const PUSH: &str = "push";

/// The members of an array that change it.
const CHANGES: [&str; 9] = ["copyWithin", "fill", "pop", PUSH, "reverse", "shift", "sort", "splice", "unshift"];

/// Whether the member `name` of an array changes it.
#[must_use]
pub fn is_change(name: &str) -> bool {
    CHANGES.contains(&name)
}

/// The members that change an array and not how many elements it has.
const KEEP_LENGTH: [&str; 4] = ["copyWithin", "fill", "reverse", "sort"];

/// Whether the member `name` of an array changes how many elements it has.
#[must_use]
pub fn changes_length(name: &str) -> bool {
    is_change(name) && !KEEP_LENGTH.contains(&name)
}

impl Calls<'_> {
    /// Records what the call at `span` of the member `name` of `object` with `args`, which gives a `result`, runs for
    /// each kind of receiver of the library that a value of its type may be.
    pub(crate) fn note_kinds(
        &mut self,
        (object, name): (&Expr, &str),
        args: &[ExprOrSpread],
        (span, result): (Span, Option<TypeId>),
    ) {
        let Some(ty) = self.program.type_of(self.file, object) else { return };
        let mut calls: Vec<KindCall> = Vec::new();
        for part in self.receivers_of(ty) {
            let part = self.program.types.widen(part);
            let kind = receiver(&mut self.program.types, part).or_else(|| self.of_tuple(part));
            let (receiver, (global, elements)) = match kind {
                Some(kind) => (part, kind),
                None if self.may_be_list(part, name) => {
                    self.program.note_called_lists();
                    let list = Type::Array { element: well_known::UNKNOWN, readonly: false };
                    (self.program.types.intern(list), ("Array", vec![well_known::UNKNOWN]))
                }
                None => continue,
            };
            if calls.iter().any(|call| call.receiver == receiver) {
                continue;
            }
            let result = result.map(|result| self.result_of(global, result));
            if let Some((symbol, arguments)) = self.of_kind((global, name), args, elements, (span, result)) {
                calls.push(KindCall { receiver, symbol: Some(symbol), arguments });
            } else if global == "Array" && name == PUSH {
                calls.push(KindCall { receiver, symbol: None, arguments: Vec::new() });
            }
        }
        self.program.set_kinds(self.file, span, calls);
    }

    /// The same as [`receiver`] for a tuple, which has the members of an array of any of its elements.
    fn of_tuple(&mut self, ty: TypeId) -> Option<(&'static str, Vec<TypeId>)> {
        let types = &mut self.program.types;
        let ty = types.expand(ty);
        let Type::Tuple { elements, .. } = types.get(ty).clone() else { return None };
        Some(("Array", vec![types.union(&elements)]))
    }

    /// The types that a value of type `ty` may be of, with the primitives that its object types take.
    fn receivers_of(&mut self, ty: TypeId) -> Vec<TypeId> {
        let types = &mut self.program.types;
        let mut all = parts(types, ty);
        let primitives: Vec<TypeId> = all.iter().flat_map(|part| self.lists.primitives(types, *part)).collect();
        all.extend(primitives);
        all
    }

    /// Whether an array may be a value of the object type `ty`, which has the member `name`.
    fn may_be_list(&mut self, ty: TypeId, name: &str) -> bool {
        let types = &mut self.program.types;
        let has_member = types.object_properties(ty).is_some_and(|all| all.iter().any(|own| own.name == name));
        has_member && self.lists.admitted(types, ty)
    }

    /// The part of `result`, what a call gives for every kind of receiver, that values of `global` have the members of,
    /// or all of it when it has none.
    fn result_of(&mut self, global: &str, result: TypeId) -> TypeId {
        let types = &mut self.program.types;
        let mut own = types.members(result);
        own.retain(|ty| receiver(types, *ty).is_some_and(|(of, _)| of == global));
        if own.is_empty() { result } else { types.union(&own) }
    }
}

/// The types that a value of type `ty` may be of, but `undefined` and `null`.
fn parts(types: &mut Interner, ty: TypeId) -> Vec<TypeId> {
    let ty = types.expand(ty);
    if let Type::Param(param) = types.get(ty) {
        let constraint = types.constraint(*param);
        return constraint.map_or_else(Vec::new, |constraint| parts(types, constraint));
    }
    present(types, ty)
}
