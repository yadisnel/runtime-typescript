//! The iterator protocol: the values of an object with `[Symbol.iterator]`, for a `for…of`, a spread or an
//! array pattern. Whatever stops before the end, or throws, closes the iterator with its `return`.

use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::body::Var;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::iterable_views::{Walk, Yields};

/// The method that gives the iterator of an object.
pub(crate) const ITERATOR: &str = "[Symbol.iterator]";

/// An iterator in use.
#[derive(Clone, Debug)]
pub(crate) struct Iterator {
    object: Value,
    /// The checker's types of the iterator.
    types: Vec<TypeId>,
    /// What its `next` gives: the type of the value, and the checker's types it may have.
    value: (Type, Vec<TypeId>),
    /// The checker's types of the objects with a value that its `next` gives.
    yielded: Vec<TypeId>,
    results: Vec<TypeId>,
    /// The list it goes over instead, when the source was an `Iterable` that has one.
    walk: Option<Walk>,
    span: Span,
}

impl Iterator {
    /// The checker's types its values may have.
    pub fn values(&self) -> &[TypeId] {
        &self.value.1
    }

    /// The type of its values.
    pub fn value_type(&self) -> &Type {
        &self.value.0
    }
}

impl FunctionCx<'_, '_> {
    /// The iterator of `source`, an object of one of the types `types`.
    pub fn iterator(&mut self, source: Value, types: &[TypeId], span: Span) -> Lower<Iterator> {
        let whole = source;
        let start = |f: &mut Self, source: Value| match f.call_plain(source, types, ITERATOR, span)? {
            Some((object, _)) => Ok(object),
            // Every object among the values of the source is a list.
            None if f.cx.is_view(f.body.type_of(whole)) => Ok(f.unforeseen_value(&Type::Ptr)),
            None => f.fail(span, "a value that is not iterable"),
        };
        let (object, walk) = if self.cx.is_view(self.body.type_of(source)) {
            let (object, walk) = self.walk(source, start)?;
            (object, Some(walk))
        } else {
            (start(self, source)?, None)
        };
        let (of, types) = (types, self.cx.results_of(types, ITERATOR));
        let Yields { yielded, results, mut values } = self.cx.yields(&types);
        let ty = if walk.is_some() {
            values.extend(self.cx.listed(of));
            let view = self.ty(source);
            self.cx.viewed(&view)
        } else {
            self.property_type(&yielded, "value", span)?.unwrap_or(Type::Undefined)
        };
        Ok(Iterator { object, types, value: (ty, values), yielded, results, walk, span })
    }

    /// The next value of `iterator`; goes to `ended` when it has no more.
    fn next_value(&mut self, iterator: &Iterator, ended: BlockId) -> Lower<Value> {
        let Some(walk) = iterator.walk else {
            let result = self.step(iterator, ended)?;
            return self.stepped(iterator, result);
        };
        if iterator.types.is_empty() {
            // Nothing but lists gets here.
            return Ok(self.next_element(iterator.object, walk, &iterator.value.0, ended));
        }
        let (join, out) = self.join(iterator.value.0.clone());
        let (list, other) = (self.body.block(), self.body.block());
        self.body.branch(walk.is_list, list, other);
        self.body.go_to(list);
        let value = self.next_element(iterator.object, walk, &iterator.value.0, ended);
        self.body.jump_with(join, value);
        self.body.go_to(other);
        let result = self.step(iterator, ended)?;
        let value = self.stepped(iterator, result)?;
        let value = self.convert(value, &iterator.value.0, iterator.span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// One step of `iterator`: goes to `ended` when it has no more values, and else gives the object with the value.
    fn step(&mut self, iterator: &Iterator, ended: BlockId) -> Lower<Value> {
        let Iterator { object, types, results, span, .. } = iterator;
        let Some((result, _)) = self.call_plain(*object, types, "next", *span)? else {
            return self.fail(*span, "an iterator without `next`");
        };
        if self.cx.properties(results, "done").is_empty() {
            return Ok(result);
        }
        let done = self.read_property(result, results, "done", *span)?;
        let done = self.truthy(done, *span)?;
        let more = self.body.block();
        self.body.branch(done, ended, more);
        self.body.go_to(more);
        Ok(result)
    }

    /// The value in `result`, which [`Self::step`] gave.
    fn stepped(&mut self, iterator: &Iterator, result: Value) -> Lower<Value> {
        if self.cx.properties(&iterator.yielded, "value").is_empty() {
            return Ok(self.undefined());
        }
        self.read_property(result, &iterator.yielded, "value", iterator.span)
    }

    /// Runs `body` with each value of `iterator`. `next` is where the body goes on with the following one, and a jump
    /// to the last block it gets closes the iterator.
    pub fn each_value(
        &mut self,
        iterator: &Iterator,
        body: impl FnOnce(&mut Self, Value, BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let (head, exit) = (self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let value = self.next_value(iterator, exit)?;
        if self.is_closed(iterator) {
            let stopped = self.body.block();
            self.with_cleanup(
                |f| {
                    body(f, value, head, stopped)?;
                    f.body.jump(head);
                    Ok(())
                },
                |f, error| f.close_after(iterator, error),
            )?;
            self.body.go_to(stopped);
            self.close(iterator)?;
            self.body.jump(exit);
        } else {
            body(self, value, head, exit)?;
            self.body.jump(head);
        }
        self.body.go_to(exit);
        Ok(())
    }

    /// The next value of `iterator` in an array pattern, and `undefined` once it has ended, which `ended` tells.
    pub fn take(&mut self, iterator: &Iterator, ended: Var) -> Lower<Value> {
        let ty = self.cx.union(&[iterator.value.0.clone(), Type::Undefined]);
        let (join, out) = self.join(ty.clone());
        let (more, over, none) = (self.body.block(), self.body.block(), self.body.block());
        let has_ended = self.body.get(ended);
        self.body.branch(has_ended, none, more);
        self.body.go_to(more);
        let value = self.next_once(iterator, ended, over)?;
        self.set_flag(ended, false);
        let value = self.convert(value, &ty, iterator.span)?;
        self.body.jump_with(join, value);
        self.body.go_to(over);
        self.body.jump(none);
        self.body.go_to(none);
        let undefined = self.undefined();
        let value = self.convert(undefined, &ty, iterator.span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The next value, with `ended` left set: an iterator that throws is not closed.
    fn next_once(&mut self, iterator: &Iterator, ended: Var, over: BlockId) -> Lower<Value> {
        self.set_flag(ended, true);
        self.next_value(iterator, over)
    }

    /// Appends the values left in `iterator` to `target`, the array of the rest of a pattern.
    pub fn take_rest(&mut self, iterator: &Iterator, ended: Var, target: Value) -> Lower<()> {
        let (head, over) = (self.body.block(), self.body.block());
        let has_ended = self.body.get(ended);
        self.body.branch(has_ended, over, head);
        self.body.go_to(head);
        let value = self.next_once(iterator, ended, over)?;
        self.append_value(target, value, iterator.span)?;
        self.body.jump(head);
        self.body.go_to(over);
        Ok(())
    }

    /// Runs `body`, the code of an array pattern, and closes `iterator` if it did not get to its end. `body` keeps in
    /// the variable it gets whether it did.
    pub fn within_iterator(
        &mut self,
        iterator: &Iterator,
        body: impl FnOnce(&mut Self, Var) -> Lower<()>,
    ) -> Lower<()> {
        let ended = self.body.var(Type::I1);
        self.set_flag(ended, false);
        if !self.is_closed(iterator) {
            return body(self, ended);
        }
        let after = self.body.block();
        self.with_cleanup(
            |f| {
                body(f, ended)?;
                f.body.jump(after);
                Ok(())
            },
            |f, error| f.unless(ended, |f| f.close_after(iterator, error)),
        )?;
        self.body.go_to(after);
        self.unless(ended, |f| f.close(iterator))
    }

    fn unless(&mut self, flag: Var, run: impl FnOnce(&mut Self) -> Lower<()>) -> Lower<()> {
        let (inside, next) = (self.body.block(), self.body.block());
        let is_set = self.body.get(flag);
        self.body.branch(is_set, next, inside);
        self.body.go_to(inside);
        run(self)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    pub fn set_flag(&mut self, flag: Var, value: bool) {
        let value = self.boolean(value);
        self.body.set(flag, value);
    }

    /// Whether `iterator` may have a `return`.
    fn is_closed(&self, iterator: &Iterator) -> bool {
        !self.cx.results_of(&iterator.types, "return").is_empty()
            || !self.holders(iterator.object, &iterator.types, Member::method("return")).classes.is_empty()
    }

    /// Calls the `return` of `iterator`, if it has one.
    fn close(&mut self, iterator: &Iterator) -> Lower<()> {
        let Some(walk) = iterator.walk else { return self.call_return(iterator) };
        let (object, next) = (self.body.block(), self.body.block());
        self.body.branch(walk.is_list, next, object);
        self.body.go_to(object);
        self.call_return(iterator)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    fn call_return(&mut self, iterator: &Iterator) -> Lower<()> {
        self.call_plain(iterator.object, &iterator.types, "return", iterator.span).map(drop)
    }

    /// The same on the way out by `error`, when there is one: what `return` throws then is lost.
    fn close_after(&mut self, iterator: &Iterator, error: Option<Value>) -> Lower<()> {
        let Some(error) = error else { return self.close(iterator) };
        let (failed, _) = self.join(Type::Ptr);
        let closed = self.body.block();
        let outer = self.body.handler.replace(failed);
        self.close(iterator)?;
        self.body.jump(closed);
        self.body.handler = outer;
        self.body.go_to(failed);
        self.body.end(Op::Throw(error));
        self.body.go_to(closed);
        Ok(())
    }

    /// Calls the method `name` of `object`, of one of the types `types`, without arguments; gives its result, an object,
    /// and the checker's types of it. None when the types have no such method.
    fn call_plain(
        &mut self,
        object: Value,
        types: &[TypeId],
        name: &str,
        span: Span,
    ) -> Lower<Option<(Value, Vec<TypeId>)>> {
        let member = Member::method(name);
        let holders = self.holders(object, types, member);
        let results = self.cx.results_of(types, name);
        if results.is_empty() && holders.classes.is_empty() {
            return Ok(None);
        }
        let result = self.cx.union(&[Type::Ptr, Type::Undefined]);
        let is_optional = self.cx.properties(types, name).iter().all(|p| p.optional);
        let result = if is_optional { result } else { Type::Ptr };
        let value = self.by_class(
            object,
            &holders,
            (&result, span),
            |f, key| {
                let value = f.invoke(object, (key, member), &[], (&Type::Ptr, span))?;
                f.convert(value, &result, span)
            },
            |f| f.call_field((object, types, name), &[], (&result, span)),
        )?;
        Ok(Some((value, results)))
    }

    /// Calls the function in the field `name` of `object` with `values`, as the function was made: a view of the object
    /// with another signature needs no adapter. The result is `undefined` for an absent one.
    fn call_field(
        &mut self,
        (object, receivers, name): (Value, &[TypeId], &str),
        values: &[Value],
        (result, span): (&Type, Span),
    ) -> Lower<Value> {
        let call = |f: &mut Self, value: Value, ty: &Type| match ty {
            Type::Closure(signature) if f.cx.never_steps(&signature.ret, result) => {
                Ok(Some(f.fail_cast(receivers[0], result)))
            }
            Type::Closure(signature) => {
                let args = f.passed(values, &signature.params, span)?;
                let value = f.call_op(Op::CallIndirect { closure: value, args }, signature.ret.clone());
                f.given_back(value, result, span).map(Some)
            }
            _ => f.absent(result, span),
        };
        self.with_field(object, (receivers, name, span), result, |f, value| {
            let Some(value) = value else { return f.absent(result, span) };
            match f.ty(value) {
                Type::Union(_) => f.per_member(value, result, call).map(Some),
                ty => call(f, value, &ty),
            }
        })
    }
}
