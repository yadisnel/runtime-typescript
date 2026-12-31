//! The reads of a `let` without a type that a function inside its own assigns. TypeScript follows the assignments of the
//! outer code alone, so in `let kept; run(() => { kept = 1; }); kept` the read is `undefined`. What the variable may hold
//! is known when the whole program is read, and then those reads are ones of a narrowed place.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{Expr, Ident};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::intern::{TypeId, well_known};

/// What takes the value of a read, and may take it as it is.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Taker {
    /// A place with this type.
    Place(TypeId),
    /// A template, which takes a primitive as it is.
    Template,
}

#[derive(Clone, Debug)]
struct Read {
    symbol: usize,
    span: Span,
    narrowed: TypeId,
    taker: Option<(Expr, Taker)>,
}

/// The reads by their file and where they begin, and the variables that an inner function assigns.
#[derive(Clone, Debug, Default)]
pub(crate) struct UntypedReads {
    reads: BTreeMap<(usize, u32), Read>,
    changed: BTreeSet<usize>,
    /// Those of them that get a value without a type.
    open: BTreeSet<usize>,
}

impl Checker {
    /// Notes a read of the variable `index`, which the assignments before it left with the type `narrowed`. The last check
    /// of a read counts.
    pub(crate) fn note_untyped_read(&mut self, index: usize, ident: &Ident, narrowed: TypeId) {
        let read = Read { symbol: index, span: ident.span, narrowed, taker: None };
        self.declared.untyped_reads.reads.insert((self.file, ident.span.lo.0), read);
    }

    /// Notes that the variable `index` gets a value of type `ty`, when a function inside its own gives it.
    pub(crate) fn note_inner_assignment(&mut self, index: usize, ty: TypeId) {
        if self.returns.last().is_none_or(|function| self.symbols[index].depth >= function.scope) {
            return;
        }
        self.declared.untyped_reads.changed.insert(index);
        if ty == well_known::ERROR {
            self.declared.untyped_reads.open.insert(index);
        }
    }

    /// Notes that a function that runs later reads the variable `index`, which may hold then what later code gives it.
    pub(crate) fn note_read_of_later(&mut self, index: usize) {
        self.declared.untyped_reads.changed.insert(index);
    }

    /// Notes that `taker` gets the value of `expr`; whether it is one of these reads.
    pub(crate) fn note_taker(&mut self, expr: &Expr, taker: Taker) -> bool {
        let Expr::Ident(name) = crate::flow::unparenthesized(expr) else { return false };
        let read = self.declared.untyped_reads.reads.get_mut(&(self.file, name.span.lo.0));
        read.map(|read| read.taker = Some((expr.clone(), taker))).is_some()
    }

    /// Once the program is read: records the reads whose variable an inner function may have changed.
    pub(crate) fn settle_untyped_reads(&mut self) {
        let UntypedReads { mut reads, changed, open } = std::mem::take(&mut self.declared.untyped_reads);
        reads.retain(|_, read| changed.contains(&read.symbol));
        for read in reads.values() {
            // It holds that until the function runs.
            self.hold(read.symbol, read.narrowed);
        }
        for index in open {
            self.declared.auto_lets.held.insert(index, vec![well_known::UNKNOWN]);
        }
        let current = self.file;
        for ((file, _), read) in reads {
            self.file = file;
            self.settle_untyped_read(&read);
        }
        self.file = current;
    }

    fn settle_untyped_read(&mut self, read: &Read) {
        let held = self.declared.auto_lets.held.get(&read.symbol).cloned().unwrap_or_default();
        let declared = self.types.union(&held);
        self.read_as_narrowed(read.span, declared, Some(read.narrowed));
        let target = match &read.taker {
            Some((expr, Taker::Place(target))) => Some((expr, *target)),
            Some((expr, Taker::Template)) if self.is_primitive(declared) => Some((expr, well_known::UNKNOWN)),
            _ => None,
        };
        if let Some((expr, target)) = target {
            self.take_as_is(expr, target);
        }
    }
}
