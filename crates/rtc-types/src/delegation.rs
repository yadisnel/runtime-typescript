//! What the code of a generator needs of the types: those of its values, of its result and of what its
//! `next` takes, and those of the iterator that a `yield*` or a `for await` goes over.

use rtc_swc::ast::Function;
use rtc_swc::common::{BytePos, Span};

use crate::binder::Checker;
use crate::intern::{TypeId, well_known};
use crate::lang_generators::{Delegation, Steps};
use crate::lib_types::{ASYNC_ITERATOR, FunctionKind, ITERATOR};

/// The generics of the library that a generator gives.
const GIVEN: [&str; 8] = [
    "Generator",
    "Iterator",
    "Iterable",
    "IterableIterator",
    "AsyncGenerator",
    "AsyncIterator",
    "AsyncIterable",
    "AsyncIterableIterator",
];

/// Who takes the steps of an iterator and gives nothing to its `next`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stepper {
    ForOf,
    Spread,
    Destructuring,
}

impl Checker {
    /// TS2763, TS2764 and TS2765: the `next` of the iterator of `ty` asks for a value that `stepper` never gives it.
    pub(crate) fn check_sends_nothing(&mut self, ty: TypeId, at: Span, stepper: Stepper, waits: bool) {
        let (code, name) = match stepper {
            Stepper::ForOf => (2763, "for-of"),
            Stepper::Spread => (2764, "array spread"),
            Stepper::Destructuring => (2765, "array destructuring"),
        };
        let Some(asked) = self.asked_beyond(ty, well_known::UNDEFINED, waits) else { return };
        let asked = self.types.display(asked);
        let message = format!(
            "Cannot iterate value because the 'next' method of its iterator expects type '{asked}', but {name} will always send 'undefined'."
        );
        self.report_official(code, at, message);
    }

    /// TS2766: a `yield*` gives the iterator of `ty` what the generator around it is given, of type `sent` when it
    /// declares one.
    pub(crate) fn check_sends(&mut self, ty: TypeId, sent: Option<TypeId>, at: Span, waits: bool) {
        let Some(sent) = sent.filter(|sent| *sent != well_known::ERROR) else { return };
        let Some(asked) = self.asked_beyond(ty, sent, waits) else { return };
        let (asked, sent) = (self.types.display(asked), self.types.display(sent));
        let message = format!(
            "Cannot delegate iteration to value because the 'next' method of its iterator expects type '{asked}', but the containing generator will always send '{sent}'."
        );
        self.report_official(2766, at, message);
    }

    /// The type that the `next` of an iterator of `ty` asks for, when a value of type `sent` does not fit it.
    fn asked_beyond(&mut self, ty: TypeId, sent: TypeId, waits: bool) -> Option<TypeId> {
        let expanded = self.types.expand(ty);
        self.types.members(expanded).into_iter().find_map(|member| {
            let of_async = if waits { self.iterator_by(member, ASYNC_ITERATOR) } else { None };
            let (iterator, steps) = match of_async {
                Some(iterator) => (iterator, Steps::Async),
                None => (self.iterator_by(member, ITERATOR)?, Steps::Plain),
            };
            let asked = self.given_by_iterator(iterator, steps)?[2]?;
            (asked != well_known::ERROR && !self.assignable(sent, asked)).then_some(asked)
        })
    }

    /// Records the types of the generator `function`, whose type is `ty`.
    pub(crate) fn record_generator(&mut self, function: &Function, ty: TypeId) {
        if !function.is_generator {
            return;
        }
        let kind = FunctionKind { is_async: function.is_async, is_generator: true, is_expression: false };
        let ret = self.first_signature(ty).map_or(well_known::ERROR, |signature| signature.ret);
        // A wider type may have other members, which a generator is not.
        let members = self.types.members(ret);
        let given = members.into_iter().find(|member| self.yield_target(kind, Some(*member)).is_some());
        let arguments = match given {
            Some(given) => (0..3).map(|at| self.library_argument(given, &GIVEN, at)).collect(),
            None => vec![self.iterated(ret), None, None],
        };
        let arguments = arguments.into_iter().map(known).collect();
        self.ir.generator(self.file, function.span, arguments);
    }

    /// Records what the `yield*` or the `for await` that begins at `at` goes over, the expression at `span` of type
    /// `source`; `waits` when it is in `async` code. Gives the type of what its iterator returns at the end.
    pub(crate) fn record_delegation(
        &mut self,
        source: TypeId,
        (at, span): (BytePos, Span),
        waits: bool,
    ) -> Option<TypeId> {
        let expanded = self.types.expand(source);
        let of_async = if waits { self.iterator_by(expanded, ASYNC_ITERATOR) } else { None };
        let (iterator, steps) = match of_async {
            Some(iterator) => (iterator, Steps::Async),
            None => match self.iterator_by(expanded, ITERATOR) {
                Some(iterator) => (iterator, if waits { Steps::Awaited } else { Steps::Plain }),
                None if waits => return self.record_either(expanded, (at, span)),
                None => return None,
            },
        };
        let arguments = self.given_by_iterator(iterator, steps)?;
        let returned = arguments[1];
        let arguments = arguments.into_iter().map(known).collect();
        self.ir.delegation(self.file, span, Delegation { at, steps, iterator: Some(iterator), arguments });
        returned
    }

    /// The same for a `source` that has members with an async iterator and others with a plain one.
    fn record_either(&mut self, source: TypeId, (at, span): (BytePos, Span)) -> Option<TypeId> {
        let mut given: [Vec<TypeId>; 3] = Default::default();
        for member in self.types.members(source) {
            let (iterator, steps) = match self.iterator_by(member, ASYNC_ITERATOR) {
                Some(iterator) => (iterator, Steps::Async),
                None => (self.iterator_by(member, ITERATOR)?, Steps::Awaited),
            };
            for (all, ty) in given.iter_mut().zip(self.given_by_iterator(iterator, steps)?) {
                all.extend(ty);
            }
        }
        let [value, returned, sent] = given.map(|all| (!all.is_empty()).then(|| self.types.union(&all)));
        let arguments = [value, returned, sent].into_iter().map(known).collect();
        self.ir.delegation(self.file, span, Delegation { at, steps: Steps::Either, iterator: None, arguments });
        returned
    }

    /// The types of the values of `iterator`, of its result and of what its `next` takes, for a caller that takes its
    /// steps in this way.
    fn given_by_iterator(&mut self, iterator: TypeId, steps: Steps) -> Option<[Option<TypeId>; 3]> {
        let next = self.property(iterator, "next").and_then(|next| self.first_signature(next))?;
        let result = if steps == Steps::Async { self.awaited(next.ret) } else { next.ret };
        let (value, returned) = self.given_by_steps(result);
        let (value, returned) = match steps {
            Steps::Awaited => (value.map(|ty| self.awaited(ty)), returned.map(|ty| self.awaited(ty))),
            _ => (value, returned),
        };
        let sent = next.params.first().filter(|param| !param.rest).map(|param| (param.ty, param.optional));
        let sent =
            sent.map(|(ty, optional)| if optional { self.types.union(&[ty, well_known::UNDEFINED]) } else { ty });
        Some([value, returned, self.library_argument(iterator, &GIVEN, 2).or(sent)])
    }

    /// The type of what the iterator of a `source`, or `source` itself when it is an iterator alone, returns at its end.
    pub(crate) fn returned_at_end(&mut self, source: TypeId, is_async: bool) -> Option<TypeId> {
        let expanded = self.types.expand(source);
        let name = if is_async { ASYNC_ITERATOR } else { ITERATOR };
        let iterator = self.iterator_by(expanded, name).unwrap_or(expanded);
        let next = self.property(iterator, "next").and_then(|next| self.first_signature(next))?;
        let result = if is_async { self.awaited(next.ret) } else { next.ret };
        self.given_by_steps(result).1
    }

    /// The type of each value that a `yield*` in an `async` generator, or a `for await`, gets of a `source`: without an
    /// async iterator, the promises among its elements are awaited.
    pub(crate) fn awaited_element(&mut self, source: TypeId) -> TypeId {
        let element = self.element_of(source);
        let expanded = self.types.expand(source);
        if self.iterator_by(expanded, ASYNC_ITERATOR).is_some() { element } else { self.awaited(element) }
    }

    /// The type of what the method `name` of a value of type `source` gives.
    fn iterator_by(&mut self, source: TypeId, name: &str) -> Option<TypeId> {
        let method = self.member_of_symbol(source, name)?;
        let mut given = Vec::new();
        for method in self.types.members(method) {
            let ret = self.first_signature(method)?.ret;
            // A method that returns `this` returns the object itself.
            given.push(if ret == well_known::ERROR { source } else { ret });
        }
        Some(self.types.union(&given))
    }

    /// The types of the values in the objects of type `result`: those of the iterator, and that of its end.
    fn given_by_steps(&mut self, result: TypeId) -> (Option<TypeId>, Option<TypeId>) {
        let result = self.types.expand(result);
        let (mut values, mut ends) = (Vec::new(), Vec::new());
        for step in self.types.members(result) {
            let done = self.property(step, "done").unwrap_or(well_known::FALSE);
            let Some(value) = self.property(step, "value") else { continue };
            if done != well_known::TRUE {
                values.push(value);
            }
            let done = self.types.members(done);
            if done.contains(&well_known::TRUE) || done.contains(&well_known::BOOLEAN) {
                ends.push(value);
            }
        }
        let mut union = |all: Vec<TypeId>| (!all.is_empty()).then(|| self.types.union(&all));
        (union(values), union(ends))
    }
}

/// `ty`, or `unknown` when nothing says what it is.
fn known(ty: Option<TypeId>) -> TypeId {
    ty.filter(|ty| *ty != well_known::ERROR).unwrap_or(well_known::UNKNOWN)
}
