//! `for…of` and spreads over the collections of `std` (009 FR-007, `contracts/cursors.md`): the class gives the number of
//! its first entry, that of the entry after another one and the value of an entry, so the loop makes no iterator.

use rtc_ir::inst::{FloatCond, IntCond};
use rtc_ir::{BlockId, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::dispatch::Holders;
use crate::iterators::ITERATOR;

/// The method that gives the first entry, or a negative number when there is none.
const FIRST: &str = "first$";
/// The one that gives the entry after another one.
const AFTER: &str = "after$";
/// The one that gives the value of an entry.
const VALUE: &str = "value$";

/// A collection that a loop goes over by its entries.
#[derive(Clone, Debug)]
pub(crate) struct Cursor {
    source: Value,
    receivers: Vec<TypeId>,
    holders: Holders,
    /// How an entry is numbered.
    number: Type,
    /// The type of the values, and the checker's types they may have.
    value: (Type, Vec<TypeId>),
    span: Span,
}

impl FunctionCx<'_, '_> {
    /// The cursor of `source`, of one of the types `types`, when every class it may be of has one. A class that writes
    /// its own iterator over the one it inherits has none.
    pub fn cursor(&mut self, source: Value, types: &[TypeId], span: Span) -> Lower<Option<Cursor>> {
        if self.cx.is_view(self.body.type_of(source)) {
            // It may be a list, which has no class.
            return Ok(None);
        }
        let (iterates, gives) = (Member::method(ITERATOR), Member::method(VALUE));
        let holders = self.holders(source, types, iterates);
        let has_cursor = |key: &usize| {
            let owner = self.cx.owner(*key, iterates);
            owner.is_some() && owner == self.cx.owner(*key, gives) && self.overriding(*key, iterates).is_empty()
        };
        if holders.others || holders.classes.is_empty() || !holders.classes.iter().all(has_cursor) {
            return Ok(None);
        }
        let mut numbers = Vec::new();
        for key in &holders.classes {
            let first = Member::method(FIRST);
            let owner = self.cx.owner(*key, first).unwrap_or(*key);
            numbers.push(self.cx.member(owner, first, span)?.signature.ret);
        }
        let number = numbers.remove(0);
        if numbers.iter().any(|other| *other != number) {
            return Ok(None);
        }
        let yields = self.cx.yields(&self.cx.results_of(types, ITERATOR));
        let ty = self.property_type(&yields.yielded, "value", span)?.unwrap_or(Type::Undefined);
        Ok(Some(Cursor { source, receivers: types.to_vec(), holders, number, value: (ty, yields.values), span }))
    }

    /// Runs `body` with the value of each entry. `next` is where the body goes on with the following one.
    pub fn each_entry(
        &mut self,
        cursor: &Cursor,
        body: impl FnOnce(&mut Self, Value, &[TypeId], BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let (ty, types) = &cursor.value;
        let place = self.body.var(cursor.number.clone());
        let first = self.entry_call(cursor, FIRST, &[], &cursor.number)?;
        self.body.set(place, first);
        let (head, inside, next, exit) = (self.body.block(), self.body.block(), self.body.block(), self.body.block());
        self.body.jump(head);
        self.body.go_to(head);
        let at = self.body.get(place);
        let is_over = self.is_below_zero(at);
        self.body.branch(is_over, exit, inside);
        self.body.go_to(inside);
        let value = self.entry_call(cursor, VALUE, &[at], ty)?;
        body(self, value, types, next, exit)?;
        self.body.jump(next);
        self.body.go_to(next);
        let after = self.entry_call(cursor, AFTER, &[at], &cursor.number)?;
        self.body.set(place, after);
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    fn is_below_zero(&mut self, number: Value) -> Value {
        if self.ty(number) == Type::F64 {
            let zero = self.number(0.0);
            return self.float(FloatCond::Lt, number, zero);
        }
        let zero = self.int(Type::I64, 0);
        self.compare(IntCond::Slt, number, zero)
    }

    /// Calls the method `name` of the collection of `cursor`, which gives a value of type `result`.
    fn entry_call(&mut self, cursor: &Cursor, name: &str, values: &[Value], result: &Type) -> Lower<Value> {
        let Cursor { source, receivers, holders, span, .. } = cursor;
        self.by_class(
            *source,
            holders,
            (result, *span),
            |f, key| {
                let member = Member::method(name);
                if holders.classes.len() > 1 && f.moves_other_list((key, member), values, (result, *span))? {
                    return Ok(f.fail_cast(receivers[0], result));
                }
                f.invoke(*source, (key, member), values, (result, *span))
            },
            |f| f.fail(*span, "a collection without a cursor"),
        )
    }
}
