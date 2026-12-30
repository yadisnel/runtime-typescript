//! The statements of the walk that keeps the places that are fresh (`stale.rs`): the ways that part and meet.

use rtc_swc::ast::{
    Decl, DoWhileStmt, ForHead, ForInStmt, ForOfStmt, ForStmt, IfStmt, LabeledStmt, Stmt, SwitchStmt, TryStmt,
    VarDeclOrExpr, WhileStmt,
};
use rtc_types::walk::{Visit, walk_stmt};

use crate::stale::Changes;
use crate::stale_walk::{Fresh, Walker, meet};

impl Walker<'_, '_> {
    /// The statements of a block. The values that it declares with `using` are disposed of at its end.
    pub fn block(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.statement(stmt);
        }
        if stmts.iter().any(|stmt| matches!(stmt, Stmt::Decl(Decl::Using(_)))) {
            self.change(&Changes::waits());
        }
    }

    pub fn statement(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Return(_) | Stmt::Throw(_) => {
                walk_stmt(self, stmt);
                self.fresh = None;
            }
            Stmt::Continue(_) => self.fresh = None,
            Stmt::Break(_) => {
                self.change(&Changes { breaks: true, ..Changes::default() });
                self.fresh = None;
            }
            Stmt::If(branch) => self.branch(branch),
            Stmt::Labeled(labeled) => self.labeled(labeled),
            Stmt::Switch(switch) => self.switch(switch),
            Stmt::Try(attempt) => self.attempt(attempt),
            Stmt::While(looping) => self.while_loop(looping),
            Stmt::DoWhile(looping) => self.do_while(looping),
            Stmt::For(looping) => self.for_loop(looping),
            Stmt::ForOf(looping) => self.for_of(looping),
            Stmt::ForIn(looping) => self.for_in(looping),
            _ => walk_stmt(self, stmt),
        }
    }

    fn branch(&mut self, branch: &IfStmt) {
        let (yes, no) = self.condition(&branch.test);
        self.fresh = yes;
        self.statement(&branch.cons);
        let after = std::mem::replace(&mut self.fresh, no);
        branch.alt.iter().for_each(|other| self.statement(other));
        self.fresh = meet(after, self.fresh.take());
    }

    /// What is left of `fresh` once code with these `changes` may have run, in part or many times.
    fn left(&self, fresh: Fresh, changes: &Changes) -> Fresh {
        fresh.map(|fresh| self.left_of(fresh, changes))
    }

    fn labeled(&mut self, labeled: &LabeledStmt) {
        let changes = self.changes_of(|walker| walker.statement(&labeled.body));
        let left = self.left(self.fresh.clone(), &changes);
        self.statement(&labeled.body);
        if changes.breaks {
            self.fresh = meet(self.fresh.take(), left);
        }
    }

    fn switch(&mut self, switch: &SwitchStmt) {
        self.expr(&switch.discriminant);
        let tests = |walker: &mut Self| {
            switch.cases.iter().filter_map(|case| case.test.as_deref()).for_each(|test| walker.expr(test));
        };
        let of_tests = self.changes_of(tests);
        let of_all = self.changes_of(|walker| switch.cases.iter().for_each(|case| walker.block(&case.cons)));
        let chosen = self.left(self.fresh.clone(), &of_tests);
        tests(self);
        self.fresh = None;
        for case in &switch.cases {
            self.fresh = meet(self.fresh.take(), chosen.clone());
            self.block(&case.cons);
        }
        if of_all.breaks || switch.cases.iter().all(|case| case.test.is_some()) {
            let left = self.left(chosen, &of_all);
            self.fresh = meet(self.fresh.take(), left);
        }
    }

    fn attempt(&mut self, attempt: &TryStmt) {
        let before = self.fresh.clone();
        let handle = |walker: &mut Self| {
            if let Some(handler) = &attempt.handler {
                handler.param.iter().for_each(|param| walker.declare(param));
                walker.block(&handler.body.stmts);
            }
        };
        let tried = self.changes_of(|walker| walker.block(&attempt.block.stmts));
        let handled = self.changes_of(handle);
        self.block(&attempt.block.stmts);
        let mut after = self.fresh.take();
        // It may throw at any place.
        let thrown = self.left(before, &tried);
        if attempt.handler.is_some() {
            self.fresh.clone_from(&thrown);
            handle(self);
            after = meet(after, self.fresh.take());
        }
        let Some(finalizer) = &attempt.finalizer else {
            self.fresh = after;
            return;
        };
        let last = self.changes_of(|walker| walker.block(&finalizer.stmts));
        self.fresh = self.left(thrown, &handled);
        self.block(&finalizer.stmts);
        let ends = self.fresh.is_some();
        self.fresh = self.left(after, &last).filter(|_| ends);
    }

    /// Walks a loop whose every turn is `turn`, which gives what is fresh where the loop ends by itself.
    fn turns(&mut self, turn: impl Fn(&mut Self) -> Fresh) {
        let changes = self.changes_of(|walker| drop(turn(walker)));
        let before = self.fresh.take();
        let head = self.left(before, &changes);
        self.fresh.clone_from(&head);
        let end = turn(self);
        self.fresh = if changes.breaks { meet(end, head) } else { end };
    }

    /// Walks the body of a loop, which `continue` may end anywhere.
    fn body(&mut self, body: &Stmt) {
        let changes = self.changes_of(|walker| walker.statement(body));
        let left = self.left(self.fresh.clone(), &changes);
        self.statement(body);
        self.fresh = meet(self.fresh.take(), left);
    }

    fn while_loop(&mut self, looping: &WhileStmt) {
        self.turns(|walker| {
            let (yes, no) = walker.condition(&looping.test);
            walker.fresh = yes;
            walker.statement(&looping.body);
            no
        });
    }

    fn do_while(&mut self, looping: &DoWhileStmt) {
        self.turns(|walker| {
            walker.body(&looping.body);
            walker.condition(&looping.test).1
        });
    }

    fn for_loop(&mut self, looping: &ForStmt) {
        looping.init.iter().for_each(|init| self.first(init));
        self.turns(|walker| {
            let (yes, no) = match &looping.test {
                Some(test) => walker.condition(test),
                None => (walker.fresh.clone(), None),
            };
            walker.fresh = yes;
            walker.body(&looping.body);
            looping.update.iter().for_each(|update| walker.expr(update));
            no
        });
        if matches!(looping.init, Some(VarDeclOrExpr::UsingDecl(_))) {
            self.change(&Changes::waits());
        }
    }

    fn for_of(&mut self, looping: &ForOfStmt) {
        self.expr(&looping.right);
        let waits = looping.is_await || matches!(looping.left, ForHead::UsingDecl(_));
        self.over(&looping.left, &looping.body, |walker| {
            walker.iterates(&looping.right);
            if waits {
                walker.change(&Changes::waits());
            }
        });
    }

    fn for_in(&mut self, looping: &ForInStmt) {
        self.expr(&looping.right);
        self.over(&looping.left, &looping.body, |_| {});
    }

    /// Walks a loop over values, each of which `next` gets.
    fn over(&mut self, head: &ForHead, body: &Stmt, next: impl Fn(&mut Self)) {
        self.turns(|walker| {
            next(walker);
            let end = walker.fresh.clone();
            walker.head(head);
            walker.statement(body);
            end
        });
        // A loop that ends before the last value closes the iterator, and the last value is disposed of.
        next(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_that_nothing_takes_leaves_the_other_as_it_is() {
        let fresh: Fresh = Some(std::collections::HashSet::new());
        assert_eq!(meet(None, fresh.clone()), fresh);
        assert_eq!(meet(fresh.clone(), None), fresh);
        assert_eq!(meet(None, None), None);
    }
}
