//! What a `let` without a type holds where each turn of a loop starts. It has no declared type that covers every turn, so
//! a turn is checked apart, with what the variable holds so far, until it leaves nothing new in it.

use std::collections::HashMap;

use rtc_swc::ast::Expr;

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{TypeId, well_known};
use crate::loop_types::Turn;

/// The most turns that are checked apart. A variable whose type grows in each of them, as with `x = [x]`, has none.
const MAX_TURNS: usize = 8;

impl Checker {
    /// Whether `symbol` is a `let` without a type of the code around a function, where nobody follows it, and one of
    /// the `paths` of the function that meet gives it no value: it has no type after them.
    pub(crate) fn is_lost<'a>(
        &self,
        symbol: usize,
        mut paths: impl Iterator<Item = &'a HashMap<usize, TypeId>>,
    ) -> bool {
        self.declared.auto_lets.typed.contains_key(&symbol)
            && self.narrowed(symbol).is_none()
            && paths.any(|types| !types.contains_key(&symbol))
    }

    /// Narrows each of `untyped`, given with what it holds before the loop, to what it holds at the start of any `turn`.
    pub(crate) fn follow_in_loop(&mut self, untyped: Vec<Fact>, turn: &Turn<'_>) {
        if untyped.is_empty() {
            return;
        }
        let mut held = untyped;
        for _ in 0..MAX_TURNS {
            let left = self.turn_apart(&held, turn);
            let next: Vec<Fact> = held.iter().map(|(index, ty)| (*index, self.with_left(*index, *ty, &left))).collect();
            if next == held {
                self.push_facts(held);
                return;
            }
            held = next;
        }
        for (index, _) in &held {
            self.report_undetermined(*index, "any");
        }
        self.push_facts(held.into_iter().map(|(index, _)| (index, well_known::ERROR)).collect());
    }

    /// `ty` with what a turn has `left` in the variable `index`. A value without a type has an error where it is made.
    fn with_left(&mut self, index: usize, ty: TypeId, left: &HashMap<usize, TypeId>) -> TypeId {
        match left.get(&index) {
            Some(left) if *left != well_known::ERROR => self.joined(index, &[ty, *left]),
            _ => ty,
        }
    }

    /// The types a turn that starts with `held` leaves in the variables where the next one starts; none when no other
    /// one does. Nothing else is kept of it: the loop is checked after.
    fn turn_apart(&mut self, held: &[Fact], turn: &Turn<'_>) -> HashMap<usize, TypeId> {
        let (reported, reads) = (self.diagnostics.len(), self.declared.deferred_reads.len());
        let (returns, exits) = (self.returns.clone(), self.exits.clone());
        let (given, evolving) = (self.declared.auto_lets.held.clone(), self.declared.evolving.clone());
        let recorded = self.ir.begin_out_of_turn();
        let first_symbol = self.symbols.len();
        let frames = self.narrowing.len();
        let start = self.state_since(frames);

        let end = self.path(&start, held.to_vec(), |c| c.turn(frames, turn));

        self.go_to(&start);
        self.narrowing.pop();
        self.ir.end_out_of_turn(recorded);
        self.declared.late_symbols.push(first_symbol..self.symbols.len());
        self.declared.auto_lets.held = given;
        self.declared.evolving = evolving;
        self.returns = returns;
        self.exits = exits;
        self.declared.deferred_reads.truncate(reads);
        self.diagnostics.truncate(reported);
        if end.dead { HashMap::new() } else { end.types }
    }

    /// Checks one `turn` of a loop, over `frames` frames, up to where the next one starts.
    fn turn(&mut self, frames: usize, turn: &Turn<'_>) {
        self.enter_growing_loop(turn.body);
        let first = turn.test.filter(|_| !turn.is_body_first);
        let facts = first.map(|test| self.pass_true(test)).unwrap_or_default();
        self.push_scope();
        (turn.bind)(self);
        let (ends, _) = self.loop_body(frames, facts, turn.body);
        self.pop_scope();
        self.meet(frames, &ends);
        if let Some(update) = turn.update {
            self.check_expr(update, None);
        }
        if let Some(test) = turn.test.filter(|_| turn.is_body_first) {
            let facts = self.pass_true(test);
            self.push_facts(facts);
        }
    }

    /// Goes past the test of a loop, where it is true, and gives what it tells.
    fn pass_true(&mut self, test: &Expr) -> Vec<Fact> {
        self.check_condition(test);
        let facts = self.facts(test, true);
        self.exits.dead |= crate::control_flow::is_known(test, false);
        let given = self.assigned_when(test, true);
        self.assign_all(&given);
        facts
    }
}
