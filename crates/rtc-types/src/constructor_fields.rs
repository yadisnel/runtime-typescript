//! The fields that the constructor of a class gives a value on every way to its end (TS2564), in the order its code
//! runs: a branch that throws or loops for ever leads nowhere, and a `return` is one more end.

use std::collections::BTreeSet;

use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, BinExpr, BinaryOp, ClassMember, DoWhileStmt, Expr, ForStmt, Function, Lit, Pat,
    Stmt, SwitchStmt, TryStmt, UnaryOp,
};

use crate::binder::Checker;
use crate::class_check::{this_member, this_members_in};
use crate::flow::unparenthesized;
use crate::walk::{Visit, walk_expr, walk_stmt};

/// The fields with a value; none where the code cannot be reached.
type Assigned = Option<BTreeSet<String>>;

impl Checker {
    /// The fields that the constructor in `body` gives a value for sure; none when it never gets to its end, where no
    /// field is missing.
    pub(crate) fn assigned_in_constructor(&self, body: &[ClassMember]) -> Option<BTreeSet<String>> {
        let Some(code) = body.iter().find_map(|member| match member {
            ClassMember::Constructor(constructor) => constructor.body.as_ref(),
            _ => None,
        }) else {
            return Some(BTreeSet::new());
        };
        let mut walk = Walk::new(Some(self));
        code.stmts.iter().for_each(|stmt| walk.stmt(stmt));
        let ends = std::mem::take(&mut walk.returns);
        ends.into_iter().fold(walk.assigned.take(), |all, one| both(all, Some(one)))
    }
}

/// The fields that `stmt` gives a value whenever it runs to its end.
pub(crate) fn assigned_by(stmt: &Stmt) -> BTreeSet<String> {
    let mut walk = Walk::new(None);
    walk.stmt(stmt);
    walk.assigned.unwrap_or_default()
}

/// A statement that a `break` or a `continue` leaves.
struct Target {
    label: Option<String>,
    /// Whether one without a label leaves it.
    is_plain: bool,
    is_loop: bool,
    breaks: Assigned,
    continues: Assigned,
}

struct Walk<'c> {
    checker: Option<&'c Checker>,
    assigned: Assigned,
    returns: Vec<BTreeSet<String>>,
    targets: Vec<Target>,
    /// The label right before the statement.
    label: Option<String>,
}

/// The fields with a value on both ways.
fn both(a: Assigned, b: Assigned) -> Assigned {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.intersection(&b).cloned().collect()),
        (a, b) => a.or(b),
    }
}

impl<'c> Walk<'c> {
    fn new(checker: Option<&'c Checker>) -> Self {
        Self { checker, assigned: Some(BTreeSet::new()), returns: Vec::new(), targets: Vec::new(), label: None }
    }

    fn assign(&mut self, names: impl IntoIterator<Item = String>) {
        if let Some(assigned) = &mut self.assigned {
            assigned.extend(names);
        }
    }

    /// Code that may not run: what it assigns does not count after it.
    fn maybe(&mut self, code: impl FnOnce(&mut Self)) {
        let before = self.assigned.clone();
        code(self);
        self.assigned = before;
    }

    /// Runs `code`, which a `break` leaves, and gives the state of each `continue`.
    fn target(&mut self, is_loop: bool, is_plain: bool, code: impl FnOnce(&mut Self)) {
        let label = self.label.take();
        self.targets.push(Target { label, is_plain, is_loop, breaks: None, continues: None });
        code(self);
        let breaks = self.targets.pop().and_then(|target| target.breaks);
        self.assigned = both(self.assigned.take(), breaks);
    }

    /// A `break`, or a `continue` when `is_continue`.
    fn leave(&mut self, label: Option<&str>, is_continue: bool) {
        let state = self.assigned.take();
        let is_it = |target: &&mut Target| match label {
            Some(label) => target.label.as_deref() == Some(label),
            None => target.is_plain && (target.is_loop || !is_continue),
        };
        let Some(target) = self.targets.iter_mut().rev().find(is_it) else { return };
        let place = if is_continue { &mut target.continues } else { &mut target.breaks };
        *place = both(place.take(), state);
    }

    /// Runs `test` and gives the states after it holds and after it does not.
    fn test(&mut self, test: &Expr) -> [Assigned; 2] {
        match unparenthesized(test) {
            Expr::Lit(Lit::Bool(known)) => {
                let state = self.assigned.take();
                if known.value { [state, None] } else { [None, state] }
            }
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => {
                let [yes, no] = self.test(&unary.arg);
                [no, yes]
            }
            Expr::Bin(bin) if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) => {
                let is_and = bin.op == BinaryOp::LogicalAnd;
                let [yes, no] = self.test(&bin.left);
                let (goes_on, stops) = if is_and { (yes, no) } else { (no, yes) };
                self.assigned = goes_on;
                let [yes, no] = self.test(&bin.right);
                if is_and { [yes, both(stops, no)] } else { [both(stops, yes), no] }
            }
            other => {
                self.expr(other);
                [self.assigned.clone(), self.assigned.take()]
            }
        }
    }

    /// One of two pieces of code, by `test`.
    fn either(&mut self, test: &Expr, yes: impl FnOnce(&mut Self), no: impl FnOnce(&mut Self)) {
        let [holds, fails] = self.test(test);
        self.assigned = holds;
        yes(self);
        let after = std::mem::replace(&mut self.assigned, fails);
        no(self);
        self.assigned = both(after, self.assigned.take());
    }

    fn for_loop(&mut self, looping: &ForStmt) {
        match &looping.init {
            Some(rtc_swc::ast::VarDeclOrExpr::Expr(init)) => self.expr(init),
            Some(rtc_swc::ast::VarDeclOrExpr::VarDecl(var)) => {
                var.decls.iter().filter_map(|one| one.init.as_deref()).for_each(|init| self.expr(init));
            }
            Some(rtc_swc::ast::VarDeclOrExpr::UsingDecl(using)) => {
                using.decls.iter().filter_map(|one| one.init.as_deref()).for_each(|init| self.expr(init));
            }
            None => {}
        }
        let [goes_on, ends] = match &looping.test {
            Some(test) => self.test(test),
            None => [self.assigned.take(), None],
        };
        self.assigned = goes_on;
        self.target(true, true, |walk| {
            walk.stmt(&looping.body);
            looping.update.iter().for_each(|update| walk.expr(update));
            walk.assigned = ends;
        });
    }

    fn do_while(&mut self, looping: &DoWhileStmt) {
        self.target(true, true, |walk| {
            walk.stmt(&looping.body);
            let continues = walk.targets.last_mut().and_then(|target| target.continues.take());
            walk.assigned = both(walk.assigned.take(), continues);
            let [_, ends] = walk.test(&looping.test);
            walk.assigned = ends;
        });
    }

    fn switch(&mut self, switch: &SwitchStmt) {
        self.expr(&switch.discriminant);
        let is_exhaustive = switch.cases.iter().any(|case| case.test.is_none())
            || self.checker.is_some_and(|checker| checker.is_exhaustive(switch.span.lo));
        self.target(false, true, |walk| {
            let mut start = walk.assigned.take();
            for case in &switch.cases {
                let falling = std::mem::replace(&mut walk.assigned, start);
                case.test.iter().for_each(|test| walk.expr(test));
                let tested = walk.assigned.take();
                walk.assigned = both(falling, tested.clone());
                start = tested;
                case.cons.iter().for_each(|stmt| walk.stmt(stmt));
            }
            if !is_exhaustive {
                walk.assigned = both(walk.assigned.take(), start);
            }
        });
    }

    fn attempt(&mut self, attempt: &TryStmt) {
        let before = self.assigned.clone();
        attempt.block.stmts.iter().for_each(|stmt| self.stmt(stmt));
        if let Some(handler) = &attempt.handler {
            // The block may throw at its start.
            let after = std::mem::replace(&mut self.assigned, before.clone());
            handler.body.stmts.iter().for_each(|stmt| self.stmt(stmt));
            self.assigned = both(after, self.assigned.take());
        }
        let Some(finalizer) = &attempt.finalizer else { return };
        let after = std::mem::replace(&mut self.assigned, before);
        finalizer.stmts.iter().for_each(|stmt| self.stmt(stmt));
        self.assigned = match (after, self.assigned.take()) {
            (Some(after), Some(last)) => Some(after.union(&last).cloned().collect()),
            _ => None,
        };
    }

    fn assignment(&mut self, assign: &AssignExpr) {
        let member = |target: &AssignTarget| match target {
            AssignTarget::Simple(rtc_swc::ast::SimpleAssignTarget::Member(member)) => this_member(member),
            _ => None,
        };
        match assign.op {
            // The right side may not run, and the name has a value when it does not, except with `&&=`.
            AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullishAssign => {
                self.maybe(|walk| walk.expr(&assign.right));
                if assign.op != AssignOp::AndAssign {
                    self.assign(member(&assign.left));
                }
            }
            _ => {
                self.expr(&assign.right);
                let mut names: Vec<String> = member(&assign.left).into_iter().collect();
                if let AssignTarget::Pat(pat) = &assign.left {
                    this_members_in(&Pat::from(pat.clone()), &mut names);
                }
                self.assign(names);
            }
        }
    }

    fn logical(&mut self, bin: &BinExpr) {
        if bin.op == BinaryOp::NullishCoalescing {
            self.expr(&bin.left);
            self.maybe(|walk| walk.expr(&bin.right));
            return;
        }
        let is_and = bin.op == BinaryOp::LogicalAnd;
        let [yes, no] = self.test(&bin.left);
        let (goes_on, stops) = if is_and { (yes, no) } else { (no, yes) };
        self.assigned = goes_on;
        self.expr(&bin.right);
        self.assigned = both(stops, self.assigned.take());
    }

    fn labeled(&mut self, label: &str, body: &Stmt) {
        let is_loop =
            matches!(body, Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForIn(_) | Stmt::ForOf(_));
        self.label = Some(label.to_owned());
        if is_loop {
            self.stmt(body);
        } else {
            self.target(false, false, |walk| walk.stmt(body));
        }
        self.label = None;
    }
}

impl<'p> Visit<'p> for Walk<'_> {
    fn stmt(&mut self, stmt: &'p Stmt) {
        match stmt {
            Stmt::Return(done) => {
                done.arg.iter().for_each(|value| self.expr(value));
                self.returns.extend(self.assigned.take());
            }
            Stmt::Throw(throw) => {
                self.expr(&throw.arg);
                self.assigned = None;
            }
            Stmt::Expr(statement) => {
                self.expr(&statement.expr);
                if self.checker.is_some_and(|checker| checker.is_never_call(&statement.expr)) {
                    self.assigned = None;
                }
            }
            Stmt::Break(left) => self.leave(left.label.as_ref().map(|label| &*label.sym), false),
            Stmt::Continue(left) => self.leave(left.label.as_ref().map(|label| &*label.sym), true),
            Stmt::Labeled(labeled) => self.labeled(&labeled.label.sym, &labeled.body),
            Stmt::If(branch) => self.either(
                &branch.test,
                |walk| walk.stmt(&branch.cons),
                |walk| branch.alt.iter().for_each(|alt| walk.stmt(alt)),
            ),
            Stmt::While(looping) => {
                let [goes_on, ends] = self.test(&looping.test);
                self.assigned = goes_on;
                self.target(true, true, |walk| {
                    walk.stmt(&looping.body);
                    walk.assigned = ends;
                });
            }
            Stmt::DoWhile(looping) => self.do_while(looping),
            Stmt::For(looping) => self.for_loop(looping),
            Stmt::ForOf(looping) => self.each(&looping.right, &looping.body),
            Stmt::ForIn(looping) => self.each(&looping.right, &looping.body),
            Stmt::Switch(switch) => self.switch(switch),
            Stmt::Try(attempt) => self.attempt(attempt),
            _ => walk_stmt(self, stmt),
        }
    }

    fn expr(&mut self, expr: &'p Expr) {
        match expr {
            Expr::Assign(assign) => self.assignment(assign),
            Expr::Cond(cond) => self.either(&cond.test, |walk| walk.expr(&cond.cons), |walk| walk.expr(&cond.alt)),
            Expr::Bin(bin)
                if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) =>
            {
                self.logical(bin);
            }
            Expr::OptChain(_) => self.maybe(|walk| walk_expr(walk, expr)),
            Expr::Arrow(_) => {}
            _ => walk_expr(self, expr),
        }
    }

    /// Another function has another `this`.
    fn function(&mut self, _function: &'p Function) {}

    fn class(&mut self, _class: &'p rtc_swc::ast::Class) {}
}

impl Walk<'_> {
    /// A loop over what `list` gives, which may be nothing.
    fn each(&mut self, list: &Expr, body: &Stmt) {
        self.expr(list);
        let ends = self.assigned.clone();
        self.target(true, true, |walk| {
            walk.stmt(body);
            walk.assigned = ends;
        });
    }
}
