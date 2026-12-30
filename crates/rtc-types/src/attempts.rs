//! What holds in the `catch` and the `finally` of a `try`: the block may stop at any point, so each of
//! its assignments may be the last one that ran.

use std::collections::HashMap;

use rtc_swc::ast::{BlockStmt, Pat, TryStmt};
use rtc_swc::common::Spanned;

use crate::binder::{Checker, SymbolKind};
use crate::control_flow::FlowState;
use crate::intern::{TypeId, well_known};
use crate::patterns::Binding;

/// A block being checked that may stop at any point.
#[derive(Clone, Debug)]
pub(crate) struct Attempt {
    /// The frames of narrowed types open where it began.
    frames: usize,
    /// How many functions were being checked there.
    functions: usize,
    /// The types after each of its assignments.
    midway: Vec<HashMap<usize, TypeId>>,
}

impl Checker {
    /// Runs `check` over a block that may stop at any point, and gives what holds wherever it may: at its start, which is
    /// here, and after each of its assignments.
    fn interrupted(&mut self, frames: usize, check: impl FnOnce(&mut Self)) -> Vec<FlowState> {
        let start = self.state_since(frames);
        self.exits.attempts.push(Attempt { frames, functions: self.returns.len(), midway: Vec::new() });
        check(self);
        let midway = self.exits.attempts.pop().map(|attempt| attempt.midway).unwrap_or_default();
        let after = midway.into_iter().map(|types| FlowState { types, ..start.clone() }).collect::<Vec<_>>();
        std::iter::once(start.clone()).chain(after).collect()
    }

    /// The innermost block that may stop here, in the function being checked.
    fn attempt_here(&mut self) -> Option<&mut Attempt> {
        let functions = self.returns.len();
        self.exits.attempts.last_mut().filter(|attempt| attempt.functions == functions)
    }

    /// Notes what holds after an assignment for the `catch` or the `finally` that an exception from here on goes to. As
    /// in the official compiler, that is the innermost one alone, and what a function called there assigns is not
    /// followed.
    pub(crate) fn note_midway(&mut self) {
        if self.exits.dead {
            return;
        }
        let Some(frames) = self.attempt_here().map(|attempt| attempt.frames) else { return };
        let types = self.state_since(frames).types;
        if let Some(attempt) = self.attempt_here()
            && attempt.midway.last() != Some(&types)
        {
            attempt.midway.push(types);
        }
    }

    /// How many points the innermost block that may stop has.
    pub(crate) fn midway_noted(&self) -> usize {
        self.exits.attempts.last().map_or(0, |attempt| attempt.midway.len())
    }

    /// Leaves it the first `count` of them.
    pub(crate) fn forget_midway(&mut self, count: usize) {
        if let Some(attempt) = self.exits.attempts.last_mut() {
            attempt.midway.truncate(count);
        }
    }

    /// A `try`: the `catch` may start at any point of it, and the `finally` runs after any point of the two.
    pub(crate) fn check_try(&mut self, attempt: &TryStmt) {
        let frames = self.open_frame();
        let mut thrown = self.interrupted(frames, |c| c.check_block(&attempt.block.stmts));
        let mut ends = vec![self.state_since(frames)];
        if let Some(handler) = &attempt.handler {
            self.meet(frames, &thrown);
            thrown = self.interrupted(frames, |c| c.check_handler(handler));
            ends.push(self.state_since(frames));
        }
        match &attempt.finalizer {
            Some(finalizer) => self.check_finalizer(finalizer, frames, &ends, &thrown),
            None => self.leave(frames, &ends),
        }
    }

    /// The `finally` of a `try` whose paths end in `ends`, or stop where `thrown` holds.
    fn check_finalizer(&mut self, finalizer: &BlockStmt, frames: usize, ends: &[FlowState], thrown: &[FlowState]) {
        self.meet(frames, ends);
        let normal = self.state_since(frames);
        // A path that returns or jumps runs it too.
        let left = ends.iter().map(|end| FlowState { types: end.types.clone(), ..thrown[0].clone() });
        self.meet(frames, &left.chain(thrown.iter().cloned()).collect::<Vec<_>>());
        self.check_block(&finalizer.stmts);
        let end = self.state_since(frames);
        // What the `finally` assigns holds over what the paths before it left.
        let mut names = Vec::new();
        finalizer.stmts.iter().for_each(|stmt| crate::flow::assigned_in(stmt, &mut names));
        let assigned = self.assigned_symbols(&names);
        let own: Vec<(usize, TypeId)> = end
            .types
            .iter()
            .filter(|(symbol, _)| assigned.contains(symbol))
            .map(|(symbol, ty)| (*symbol, *ty))
            .collect();
        if !end.dead {
            // The exception goes on to the `try` around this one.
            self.meet(frames, thrown);
            for (symbol, ty) in &own {
                self.narrow_to(*symbol, *ty);
            }
            self.note_midway();
        }
        let after = FlowState {
            assigned: normal.assigned.iter().zip(&end.assigned).map(|(a, b)| *a || *b).collect(),
            types: normal.types.into_iter().chain(own).collect(),
            dead: normal.dead || end.dead,
            super_pending: normal.super_pending && end.super_pending,
        };
        self.leave(frames, &[after]);
    }

    /// The `catch` of a `try`, with its binding typed `unknown` (`useUnknownInCatchVariables`).
    fn check_handler(&mut self, handler: &rtc_swc::ast::CatchClause) {
        self.push_scope();
        if let Some(Pat::Ident(binding)) = &handler.param {
            let ty = binding.type_ann.as_ref().map_or(well_known::UNKNOWN, |t| self.resolve(&t.type_ann));
            self.check_catch_annotation(binding);
            let index = self.declare(&binding.id.sym, ty, SymbolKind::Let, binding.id.span);
            self.symbols[index].reached = true;
            self.mark_assigned(index);
        } else if let Some(pattern) = &handler.param {
            // A destructured binding reads what is thrown, of unknown type.
            self.bind_pattern(pattern, well_known::UNKNOWN, Binding::New(SymbolKind::Let));
        }
        self.check_catch_redeclarations(handler);
        self.check_block(&handler.body.stmts);
        self.pop_scope();
    }

    /// What is thrown has no known type: an annotation may only say so (TS1196).
    fn check_catch_annotation(&mut self, binding: &rtc_swc::ast::BindingIdent) {
        use rtc_swc::ast::{TsKeywordTypeKind, TsType};
        let Some(annotation) = &binding.type_ann else { return };
        let open = matches!(annotation.type_ann.as_ref(), TsType::TsKeywordType(k)
            if matches!(k.kind, TsKeywordTypeKind::TsAnyKeyword | TsKeywordTypeKind::TsUnknownKeyword));
        if !open {
            let message = "Catch clause variable type annotation must be 'any' or 'unknown' if specified.";
            self.report_official(1196, annotation.type_ann.span(), message.to_owned());
        }
    }
}
