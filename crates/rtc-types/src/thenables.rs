//! What awaiting a value gives (007 FR-001): the value of a promise, what an object with a `then` method hands to its
//! first callback, and any other value itself.

use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

/// Where a value is awaited, which chooses the error of one that cannot be.
#[derive(Clone, Copy)]
pub(crate) enum Awaiting {
    Operand,
    Returned,
    Yielded,
}

/// Why a value with a `then` method cannot be awaited.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Refused {
    /// Its `then` takes no callback.
    NoCallback,
    /// Its `then` gives the value itself again.
    Circular,
}

/// What a `then` member says of the value that has it.
enum Then {
    /// It cannot be called: the value is awaited as any other.
    Plain,
    Gives(TypeId),
    NoCallback,
}

impl Checker {
    /// The type awaiting a value of type `ty` gives; the error type for one that cannot be awaited.
    pub(crate) fn awaited(&mut self, ty: TypeId) -> TypeId {
        self.awaited_within(ty, &mut Vec::new()).unwrap_or(well_known::ERROR)
    }

    /// [`Checker::awaited`], with the error of a value that cannot be awaited reported at `at`: TS1062 when its `then`
    /// gives the value again, TS1320, TS1058 or TS1321 when it takes no callback.
    pub(crate) fn awaited_at(&mut self, ty: TypeId, at: Span, awaiting: Awaiting) -> TypeId {
        let refused = match self.awaited_within(ty, &mut Vec::new()) {
            Ok(value) => return value,
            Err(refused) => refused,
        };
        let (official, message) = match (refused, awaiting) {
            (Refused::Circular, _) => (
                1062,
                "Type is referenced directly or indirectly in the fulfillment callback of its own 'then' method.",
            ),
            (Refused::NoCallback, Awaiting::Operand) => (
                1320,
                "Type of 'await' operand must either be a valid promise or must not contain a callable 'then' member.",
            ),
            (Refused::NoCallback, Awaiting::Returned) => (
                1058,
                "The return type of an async function must either be a valid promise or must not contain a callable 'then' member.",
            ),
            (Refused::NoCallback, Awaiting::Yielded) => (
                1321,
                "Type of 'yield' operand in an async generator must either be a valid promise or must not contain a callable 'then' member.",
            ),
        };
        self.report_official(official, at, message.to_owned());
        well_known::ERROR
    }

    /// `open` holds the types whose `then` led here.
    fn awaited_within(&mut self, ty: TypeId, open: &mut Vec<TypeId>) -> Result<TypeId, Refused> {
        let mut values = Vec::new();
        for member in self.types.members(ty) {
            values.push(self.awaited_member(member, open)?);
        }
        Ok(self.types.union(&values))
    }

    fn awaited_member(&mut self, member: TypeId, open: &mut Vec<TypeId>) -> Result<TypeId, Refused> {
        let value = match self.library_argument(member, &["Promise", "PromiseLike"], 0) {
            Some(value) => value,
            None => match self.then_of(member) {
                Then::Plain if self.may_be_awaited(member) => return Ok(self.utility("Awaited", &[member])),
                Then::Plain => return Ok(member),
                Then::Gives(value) => value,
                Then::NoCallback => return Err(Refused::NoCallback),
            },
        };
        if open.contains(&member) {
            return Err(Refused::Circular);
        }
        open.push(member);
        let awaited = self.awaited_within(value, open);
        open.pop();
        awaited
    }

    /// Whether `ty` is a type parameter that may be a promise: what awaiting it gives is known with its argument.
    fn may_be_awaited(&mut self, ty: TypeId) -> bool {
        if !self.is_bare_parameter(ty) {
            return false;
        }
        let known = self.constraint_of(ty);
        self.types.members(known).into_iter().any(|member| {
            self.is_bare(member)
                || self.library_argument(member, &["Promise", "PromiseLike"], 0).is_some()
                || self.is_thenable(member)
        })
    }

    /// Whether `ty` has a `then` method that gives a value to its first callback.
    pub(crate) fn is_thenable(&mut self, ty: TypeId) -> bool {
        matches!(self.then_of(ty), Then::Gives(_))
    }

    fn then_of(&mut self, ty: TypeId) -> Then {
        let expanded = self.types.expand(ty);
        if !matches!(self.types.get(expanded), Type::Object { .. }) {
            return Then::Plain;
        }
        let Some(then) = self.property(ty, "then") else { return Then::Plain };
        let callable = self.non_null(then);
        let signatures = self.calls_of(callable);
        if signatures.is_empty() {
            return Then::Plain;
        }
        // A `then` that may be missing is no promise's.
        if callable != then {
            return Then::NoCallback;
        }
        let mut given: Option<TypeId> = None;
        for signature in signatures {
            let Some(callback) = signature.params.first().map(|param| param.ty) else { continue };
            let callback = self.non_null(callback);
            let calls = self.calls_of(callback);
            if calls.is_empty() {
                continue;
            }
            let firsts: Vec<TypeId> =
                calls.iter().map(|call| call.params.first().map_or(well_known::NEVER, |param| param.ty)).collect();
            let value = self.types.union(&firsts);
            given = Some(given.map_or(value, |known| self.fitting_both(known, value)));
        }
        given.map_or(Then::NoCallback, Then::Gives)
    }

    /// What the callbacks of two overloads are both called with.
    fn fitting_both(&mut self, one: TypeId, other: TypeId) -> TypeId {
        if self.assignable(one, other) {
            return one;
        }
        if self.assignable(other, one) {
            return other;
        }
        let objects = [one, other].map(|ty| self.types.expand(ty));
        if objects.iter().all(|ty| matches!(self.types.get(*ty), Type::Object { .. })) {
            self.intersection(&[one, other])
        } else {
            well_known::NEVER
        }
    }

    fn calls_of(&mut self, ty: TypeId) -> Vec<crate::intern::Signature> {
        let expanded = self.types.expand(ty);
        match self.types.get(expanded) {
            Type::Object { calls, .. } => calls.clone(),
            _ => Vec::new(),
        }
    }
}
