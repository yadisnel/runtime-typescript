//! The statements that divide the paths of a function and what holds where they meet (007 T007, FR-003): which names
//! are assigned, and the type each one is narrowed to. A path that returns, throws or jumps takes no part in what
//! holds after the statement it leaves.

use std::collections::HashMap;

use rtc_swc::ast::{Expr, ForHead, ForInStmt, ForOfStmt, ForStmt, IfStmt, LabeledStmt, Lit, Pat, Stmt};
use rtc_swc::ast::{SwitchCase, SwitchStmt, TryStmt};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::codes;
use crate::flow::Fact;
use crate::intern::{Type, TypeId, well_known};
use crate::loop_types::Turn;
use crate::patterns::Binding;
use crate::truthiness::Guarded;

/// What holds at a point of a function.
#[derive(Clone, Debug)]
pub(crate) struct FlowState {
    /// Whether each symbol is assigned.
    assigned: Vec<bool>,
    /// The types the symbols are narrowed to since the statement the state is of began.
    types: HashMap<usize, TypeId>,
    /// Whether no path gets here.
    dead: bool,
    /// Whether a derived constructor may get here without having called `super()`.
    super_pending: bool,
}

/// The statements being checked that a jump may leave, and whether the point being checked is past one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Exits {
    /// The statements a `break` or a `continue` may leave, innermost last.
    targets: Vec<Target>,
    /// Whether no path of the function gets to the point being checked.
    pub dead: bool,
}

/// A statement being checked that a `break` or a `continue` may leave.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    /// Its label; a loop or a `switch` has none of its own.
    label: Option<String>,
    is_loop: bool,
    /// The frames of narrowed types open where it began.
    frames: usize,
    breaks: Vec<FlowState>,
    continues: Vec<FlowState>,
}

/// The clauses of a `switch` that share statements: the last one that has them and the empty ones before it.
#[derive(Clone, Copy)]
struct Group {
    first: usize,
    last: usize,
}

impl Group {
    fn holds(self, clause: usize) -> bool {
        (self.first..=self.last).contains(&clause)
    }

    fn has_default(self, switch: &SwitchStmt) -> bool {
        switch.cases[self.first..=self.last].iter().any(|case| case.test.is_none())
    }
}

impl Checker {
    /// What holds here, with the types narrowed since `frames` frames were open.
    fn state_since(&self, frames: usize) -> FlowState {
        let types = self.narrowing.iter().skip(frames).flat_map(|frame| frame.iter().map(|(s, ty)| (*s, *ty)));
        FlowState {
            assigned: self.symbols.iter().map(|s| s.assigned).collect(),
            types: types.collect(),
            dead: self.exits.dead,
            super_pending: self.super_pending,
        }
    }

    /// Goes back to a state taken with the same frames open.
    fn go_to(&mut self, state: &FlowState) {
        for (symbol, assigned) in self.symbols.iter_mut().zip(&state.assigned) {
            symbol.assigned = *assigned;
        }
        self.exits.dead = state.dead;
        self.super_pending = state.super_pending;
        self.narrowing.push(state.types.clone());
    }

    /// Checks one of the paths that part from `start`, where `facts` hold, and gives what holds at its end.
    fn path(&mut self, start: &FlowState, facts: Vec<Fact>, check: impl FnOnce(&mut Self)) -> FlowState {
        let frames = self.narrowing.len();
        self.go_to(start);
        self.push_facts(facts);
        check(self);
        let end = self.state_since(frames);
        self.narrowing.truncate(frames);
        end
    }

    /// The point where the paths that end in `states` meet, in a frame of its own over `frames` others: a name is assigned when it is
    /// in every path that gets here, and holds what any of them leaves in it.
    fn meet(&mut self, frames: usize, states: &[FlowState]) {
        self.narrowing.truncate(frames);
        let live: Vec<&FlowState> = states.iter().filter(|state| !state.dead).collect();
        self.exits.dead = live.is_empty();
        self.super_pending = live.iter().any(|state| state.super_pending);
        let mut changed: Vec<usize> = live.iter().flat_map(|state| state.types.keys().copied()).collect();
        changed.sort_unstable();
        changed.dedup();
        let mut facts: HashMap<usize, TypeId> = HashMap::new();
        for symbol in changed {
            let held: Vec<TypeId> = live.iter().map(|state| self.type_in(state, symbol)).collect();
            facts.insert(symbol, self.joined(symbol, &held));
        }
        for (index, symbol) in self.symbols.iter_mut().enumerate() {
            let before = symbol.assigned;
            symbol.assigned = live.iter().all(|state| state.assigned.get(index).copied().unwrap_or(before));
        }
        self.narrowing.push(facts);
    }

    /// What tells the paths of a logical operator apart: what holds where its right operand runs, and where it does not.
    /// None for an operator whose operands always run.
    pub(crate) fn operand_paths(&mut self, binary: &rtc_swc::ast::BinExpr) -> Option<(Vec<Fact>, Vec<Fact>)> {
        use rtc_swc::ast::BinaryOp;
        match binary.op {
            BinaryOp::LogicalAnd => Some((self.facts(&binary.left, true), self.facts(&binary.left, false))),
            BinaryOp::LogicalOr => Some((self.facts(&binary.left, false), self.facts(&binary.left, true))),
            BinaryOp::NullishCoalescing => {
                let read = self.reference(&binary.left);
                let present = read.map(|(symbol, ty)| (symbol, self.non_null(ty)));
                Some((Vec::new(), present.into_iter().collect()))
            }
            _ => None,
        }
    }

    /// Checks `operand`, which runs where `runs` holds and not where `skips` does; what it assigns joins what the
    /// variable holds when it does not run.
    pub(crate) fn checked_on_path<T>(
        &mut self,
        operand: &Expr,
        (runs, skips): (Vec<Fact>, Vec<Fact>),
        check: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let super_pending = self.super_pending;
        self.push_facts(runs.clone());
        let given = check(self);
        // It may not run, and call no `super()`.
        self.super_pending = super_pending;
        let ran = self.narrowing.pop().unwrap_or_default();
        let skipped = skips.iter().copied().collect();
        let held = self.join_assigned(&[(runs.as_slice(), ran), (skips.as_slice(), skipped)]);
        let place = self.operand_place(operand);
        if held.is_empty() {
            self.declared.skipped_operands.remove(&place);
        } else {
            self.declared.skipped_operands.insert(place, held);
        }
        given
    }

    /// Checks two operands of which one runs, the first where the first facts hold and the second where the others do.
    pub(crate) fn checked_on_both<T>(
        &mut self,
        (first, second): (Vec<Fact>, Vec<Fact>),
        mut check: impl FnMut(&mut Self, bool) -> T,
    ) -> (T, T) {
        let start = self.super_pending;
        self.push_facts(first.clone());
        let a = check(self, true);
        let pending = std::mem::replace(&mut self.super_pending, start);
        let after_first = self.narrowing.pop().unwrap_or_default();
        self.push_facts(second.clone());
        let b = check(self, false);
        self.super_pending |= pending;
        let after_second = self.narrowing.pop().unwrap_or_default();
        self.join_assigned(&[(first.as_slice(), after_first), (second.as_slice(), after_second)]);
        (a, b)
    }

    /// The variables that two paths, each given with the facts it began with and what it left, assign have after them
    /// the types of both. Gives those of the second one.
    fn join_assigned(&mut self, paths: &[(&[Fact], HashMap<usize, TypeId>); 2]) -> Vec<Fact> {
        let mut assigned: Vec<usize> = Vec::new();
        for (facts, left) in paths {
            let began: HashMap<usize, TypeId> = facts.iter().copied().collect();
            assigned
                .extend(left.iter().filter(|(symbol, ty)| began.get(*symbol) != Some(*ty)).map(|(symbol, _)| *symbol));
        }
        assigned.sort_unstable();
        assigned.dedup();
        let mut on_second = Vec::new();
        for symbol in assigned {
            let here = self.type_here(symbol);
            let held = paths.each_ref().map(|(_, left)| left.get(&symbol).copied().unwrap_or(here));
            let ty = self.joined(symbol, &held);
            self.narrow_to(symbol, ty);
            on_second.push((symbol, held[1]));
        }
        on_second
    }

    /// [`Self::meet`] at the end of the statement that began with `frames` frames open.
    fn leave(&mut self, frames: usize, states: &[FlowState]) {
        self.meet(frames, states);
        self.close_frame();
    }

    /// Closes the innermost frame of narrowed types, whose types stay in force in the one around it.
    fn close_frame(&mut self) {
        for (symbol, ty) in self.narrowing.pop().unwrap_or_default() {
            self.narrow_to(symbol, ty);
        }
    }

    /// Opens a frame for what a statement narrows, and gives how many were open.
    fn open_frame(&mut self) -> usize {
        let frames = self.narrowing.len();
        self.narrowing.push(HashMap::new());
        frames
    }

    /// The type `symbol` has in `state`, taken with the frames open now.
    fn type_in(&mut self, state: &FlowState, symbol: usize) -> TypeId {
        if let Some(ty) = state.types.get(&symbol) {
            return *ty;
        }
        if let Some(assigned) = state.assigned.get(symbol) {
            self.symbols[symbol].assigned = *assigned;
        }
        self.type_here(symbol)
    }

    /// The type of `symbol` where paths that leave the types `held` in it meet. A type that narrows another one says
    /// nothing more than it, unless the declaration names both.
    fn joined(&mut self, symbol: usize, held: &[TypeId]) -> TypeId {
        let whole = self.types.union(held);
        if held.iter().all(|ty| *ty == whole) {
            return whole;
        }
        let declared = self.opened(self.symbols[symbol].ty);
        let named = self.types.members(declared);
        let members = self.types.members(whole);
        if members.iter().all(|member| named.contains(member)) {
            return whole;
        }
        let mut kept: Vec<TypeId> = Vec::new();
        for (i, member) in members.iter().enumerate() {
            let covered = members.iter().enumerate().any(|(j, other)| {
                i != j && self.assignable(*member, *other) && (j < i || !self.assignable(*other, *member))
            });
            if named.contains(member) || !covered {
                kept.push(*member);
            }
        }
        self.types.union(&kept)
    }

    /// Marks that no path goes past this point.
    pub(crate) fn leave_path(&mut self) {
        self.exits.dead = true;
    }

    /// A `break` or, with `again`, a `continue`: to the statement labelled `label`, or to the innermost one it leaves.
    pub(crate) fn jump(&mut self, label: Option<&str>, again: bool) {
        let targets = &self.exits.targets;
        let at = match label {
            None => targets.iter().rposition(|t| t.label.is_none() && (t.is_loop || !again)),
            Some(label) => targets.iter().rposition(|t| t.label.as_deref() == Some(label)),
        };
        // `continue label` goes on with the loop the label is of.
        let at = if again { at.and_then(|at| (at..targets.len()).find(|i| targets[*i].is_loop)) } else { at };
        if let Some(at) = at {
            let state = self.state_since(self.exits.targets[at].frames);
            let target = &mut self.exits.targets[at];
            if again { &mut target.continues } else { &mut target.breaks }.push(state);
        }
        self.leave_path();
    }

    fn enter_target(&mut self, label: Option<String>, is_loop: bool, frames: usize) {
        self.exits.targets.push(Target { label, is_loop, frames, breaks: Vec::new(), continues: Vec::new() });
    }

    /// What holds at each `break` and at each `continue` of the statement entered last.
    fn leave_target(&mut self) -> (Vec<FlowState>, Vec<FlowState>) {
        self.exits.targets.pop().map(|target| (target.breaks, target.continues)).unwrap_or_default()
    }

    /// An `if`: each branch under what its test tells.
    pub(crate) fn check_if(&mut self, branch: &IfStmt) {
        self.check_condition(&branch.test);
        self.check_known_truthy(&branch.test, &[Guarded::Stmt(&branch.cons)]);
        if let Stmt::Empty(empty) = branch.cons.as_ref() {
            let message = "The body of an 'if' statement cannot be the empty statement.".to_owned();
            self.report_official(1313, empty.span, message);
        }
        let (yes, no) = (self.facts(&branch.test, true), self.facts(&branch.test, false));
        let frames = self.narrowing.len();
        let start = self.state_since(frames);
        let taken = |value: bool| FlowState { dead: start.dead || is_known(&branch.test, !value), ..start.clone() };
        let given = [true, false].map(|value| self.assigned_when(&branch.test, value));
        let then = self.path(&taken(true), yes, |c| {
            c.assign_all(&given[0]);
            c.check_stmt(&branch.cons);
        });
        let otherwise = self.path(&taken(false), no, |c| {
            c.assign_all(&given[1]);
            if let Some(alt) = &branch.alt {
                c.check_stmt(alt);
            }
        });
        self.leave(frames, &[then, otherwise]);
    }

    /// Whether the clauses of the `switch` at `at`, which has no `default`, take every value.
    pub(crate) fn is_exhaustive(&self, at: BytePos) -> bool {
        self.declared.exhaustive.contains(&(self.file, at))
    }

    /// A `switch`: its clauses share one scope, as in the official compiler.
    pub(crate) fn check_switch(&mut self, switch: &SwitchStmt) {
        let discriminant = self.check_expr(&switch.discriminant, None);
        let frames = self.narrowing.len();
        // A `break` in a switch leaves the switch, not a loop around it.
        self.enter_target(None, false, frames);
        self.push_scope();
        let names = crate::check_decl::assigned_names(switch.cases.iter().flat_map(|case| &case.cons));
        self.declared.auto_lets.assigned_names.push(names);
        self.hoist_stmts(switch.cases.iter().flat_map(|case| &case.cons));
        let values = self.case_values(switch, discriminant);
        let start = self.state_since(frames);
        let mut falling: Option<FlowState> = None;
        let last = switch.cases.len().saturating_sub(1);
        let mut first = 0;
        for (i, case) in switch.cases.iter().enumerate() {
            self.check_using_in_case(case);
            if case.cons.is_empty() && i < last {
                continue;
            }
            // A clause starts from the switch's start, or also from the end of the clause that falls into it.
            let facts = self.group_facts(switch, &values, Some(Group { first, last: i }));
            let entry = self.path(&start, facts, |_| {});
            let entries: Vec<FlowState> = falling.take().into_iter().chain([entry]).collect();
            self.meet(frames, &entries);
            for stmt in &case.cons {
                self.check_stmt(stmt);
            }
            if !self.exits.dead && i < last {
                self.report(codes::FALLTHROUGH, case.span, "Fallthrough case in switch.".to_owned());
            }
            falling = Some(self.state_since(frames));
            self.narrowing.truncate(frames);
            first = i + 1;
        }
        // After the switch: each `break`, the end of the last clause, and the start when no clause takes the value.
        let (mut ends, _) = self.leave_target();
        ends.extend(falling);
        if switch.cases.iter().all(|case| case.test.is_some()) {
            let facts = self.group_facts(switch, &values, None);
            let skipped = self.path(&start, facts, |_| {});
            let is_exhaustive = self.covers_all(switch, discriminant, &values);
            if is_exhaustive {
                self.declared.exhaustive.insert((self.file, switch.span.lo));
            }
            let dead = skipped.dead || is_exhaustive;
            ends.push(FlowState { dead, ..skipped });
        }
        self.leave(frames, &ends);
        // Past clauses that take every value and leave, the value of the `switch` is `never`.
        for (symbol, ty) in ends.last().filter(|_| self.exits.dead).map(|skipped| &skipped.types).into_iter().flatten()
        {
            self.narrow_to(*symbol, *ty);
        }
        self.declared.auto_lets.assigned_names.pop();
        self.pop_scope();
    }

    /// The type of each clause's value, checked against the discriminant's type (`None` for `default`).
    fn case_values(&mut self, switch: &SwitchStmt, discriminant: TypeId) -> Vec<Option<TypeId>> {
        let mut value_of = |test: &Expr| {
            let value = self.check_expr(test, None);
            self.check_case_value(discriminant, value, test.span());
            value
        };
        switch.cases.iter().map(|case| case.test.as_deref().map(&mut value_of)).collect()
    }

    /// A `case` value the `switch` value can never equal, as an equality compares them (TS2678).
    fn check_case_value(&mut self, discriminant: TypeId, value: TypeId, span: Span) {
        if self.comparable(discriminant, value) {
            return;
        }
        let (a, b) = (self.types.display(value), self.types.display(discriminant));
        self.report_numbered(codes::COMPARISON, 2678, span, format!("Type '{a}' is not comparable to type '{b}'."));
    }

    /// What holds where the clauses of `group` start, or where no clause takes the value.
    fn group_facts(&mut self, switch: &SwitchStmt, values: &[Option<TypeId>], group: Option<Group>) -> Vec<Fact> {
        let conditions = is_true(&switch.discriminant);
        let is_default = group.is_none_or(|group| group.has_default(switch));
        if !conditions && !is_typeof(&switch.discriminant) {
            let all: Vec<TypeId> = values.iter().flatten().copied().collect();
            let own = group.map_or(&[][..], |group| &values[group.first..=group.last]);
            let own: Vec<TypeId> = own.iter().flatten().copied().collect();
            return self.switch_facts(&switch.discriminant, &own, is_default.then_some(&all));
        }
        let frames = self.narrowing.len();
        for (i, case) in switch.cases.iter().enumerate() {
            // The conditions of the clauses before these are false, and in the `default` those of all the others.
            let is_own = group.is_some_and(|group| group.holds(i));
            let is_before = conditions && group.is_some_and(|group| i < group.first);
            if is_before || is_default && !is_own {
                self.push_condition(switch, case, false);
            }
        }
        if let Some(group) = group.filter(|_| !is_default) {
            let start = self.narrowing.len();
            let here = self.state_since(start);
            let mut taken = Vec::new();
            for case in &switch.cases[group.first..=group.last] {
                self.push_condition(switch, case, true);
                taken.push(FlowState { dead: false, ..self.state_since(start) });
                self.narrowing.truncate(start);
            }
            self.meet(start, &taken);
            self.exits.dead = here.dead;
        }
        let facts = self.state_since(frames).types.into_iter().collect();
        self.narrowing.truncate(frames);
        facts
    }

    /// Adds what the value of a clause tells when it is, or is not, the one of the `switch`.
    fn push_condition(&mut self, switch: &SwitchStmt, case: &SwitchCase, holds: bool) {
        let Some(test) = case.test.as_deref() else { return };
        let facts = if is_true(&switch.discriminant) {
            self.facts(test, holds)
        } else {
            self.compared(&switch.discriminant, test, holds, false)
        };
        self.push_facts(facts);
    }

    /// Whether the clauses take every value the `switch` may be given.
    fn covers_all(&mut self, switch: &SwitchStmt, discriminant: TypeId, values: &[Option<TypeId>]) -> bool {
        if let Expr::Unary(tag) = crate::flow::unparenthesized(&switch.discriminant)
            && is_typeof(&switch.discriminant)
        {
            let Some(ty) = self.ir.type_of(self.file, &tag.arg) else { return false };
            return crate::flow::tags_covered(&self.types, ty, switch.cases.iter().filter_map(|c| c.test.as_deref()));
        }
        let covered: Vec<TypeId> = values.iter().flatten().copied().collect();
        self.covers_units(discriminant, &covered)
    }

    /// A labelled statement: after it, what holds where its body ends and at each `break` to its label.
    pub(crate) fn check_labelled(&mut self, labeled: &LabeledStmt) {
        let frames = self.open_frame();
        self.enter_target(Some(labeled.label.sym.to_string()), false, frames);
        self.check_stmt(&labeled.body);
        let end = self.state_since(frames);
        let (mut ends, _) = self.leave_target();
        ends.push(end);
        self.leave(frames, &ends);
    }

    /// The body of a loop, checked where `facts` hold: what holds where it goes on to the next turn, and at each
    /// `break`.
    fn loop_body(&mut self, frames: usize, facts: Vec<Fact>, body: &Stmt) -> (Vec<FlowState>, Vec<FlowState>) {
        self.enter_target(None, true, frames);
        self.push_facts(facts);
        self.check_stmt(body);
        let end = self.state_since(frames);
        self.leave_growing_loop();
        let (breaks, mut turns) = self.leave_target();
        turns.push(end);
        (turns, breaks)
    }

    /// The point where the test of a loop is false, with what the test itself assigns, `tested`, in force.
    fn test_failed(&mut self, frames: usize, head: &[FlowState], test: &Expr, tested: &FlowState) -> FlowState {
        self.meet(frames, head);
        let mut names = Vec::new();
        crate::flow::assigned_in_expr(test, &mut names);
        for symbol in self.assigned_symbols(&names) {
            if let Some(ty) = tested.types.get(&symbol) {
                self.push_facts(vec![(symbol, *ty)]);
            }
            self.symbols[symbol].assigned |= tested.assigned.get(symbol).copied().unwrap_or(false);
        }
        self.pass_failed(test);
        self.state_since(frames)
    }

    /// What the variable `index`, with a `held` where `test` starts, has where `test` is true. The errors of the test are
    /// reported where the loop is checked.
    pub(crate) fn held_where_true(&mut self, index: usize, held: TypeId, test: &Expr) -> TypeId {
        let start = self.state_since(self.narrowing.len());
        let reported = self.diagnostics.len();
        let end = self.path(&start, vec![(index, held)], |c| {
            c.check_condition(test);
            let facts = c.facts(test, true);
            c.push_facts(facts);
        });
        self.diagnostics.drain(reported..);
        self.go_to(&start);
        self.narrowing.pop();
        end.types.get(&index).copied().unwrap_or(held)
    }

    /// Goes past the test of a loop, where it is false.
    fn pass_failed(&mut self, test: &Expr) {
        let facts = self.facts(test, false);
        self.push_facts(facts);
        let given = self.assigned_when(test, false);
        self.assign_all(&given);
        self.exits.dead |= is_true(test);
    }

    /// Drops from the diagnostics of the test of a loop, `in_test`, that a `let` without a type may be `undefined`, when a
    /// turn leaves in it a value of an unknown type, made from that `undefined`: the body has the error (`x = x + 1`).
    fn forget_unknown_reads(&mut self, in_test: std::ops::Range<usize>, turns: &[FlowState]) {
        if in_test.is_empty() {
            return;
        }
        let is_unknown = |(symbol, ty): (&usize, &TypeId)| {
            *ty == well_known::ERROR && self.declared.auto_lets.typed.contains_key(symbol)
        };
        let unknown = turns.iter().flat_map(|turn| turn.types.iter().filter(|fact| is_unknown(*fact)));
        let messages: Vec<String> =
            unknown.map(|(symbol, _)| format!("'{}' is possibly 'undefined'.", self.symbols[*symbol].name)).collect();
        let has_error = self.diagnostics[in_test.end..].iter().any(|d| d.code == codes::POSSIBLY_UNDEFINED);
        let mut at = 0..;
        self.diagnostics.retain(|d| {
            let is_in_test = at.next().is_some_and(|at| in_test.contains(&at));
            !(is_in_test && has_error && messages.contains(&d.message))
        });
    }

    /// A `while`: its test, then its body where the test is true, and again.
    pub(crate) fn check_while(&mut self, test: &Expr, body: &Stmt) {
        let frames = self.open_frame();
        let entry = self.state_since(frames);
        self.widen_loop_assignments(&Turn { test: Some(test), ..Turn::of(body) });
        let before = self.diagnostics.len();
        self.check_condition(test);
        let in_test = before..self.diagnostics.len();
        let tested = self.state_since(frames);
        let facts = self.facts(test, true);
        self.exits.dead |= is_known(test, false);
        let given = self.assigned_when(test, true);
        self.assign_all(&given);
        let (mut head, mut ends) = self.loop_body(frames, facts, body);
        self.forget_unknown_reads(in_test, &head);
        head.push(entry);
        ends.push(self.test_failed(frames, &head, test, &tested));
        self.leave(frames, &ends);
    }

    /// A `do…while`: the body runs at least once, so what it assigns is assigned after the loop.
    pub(crate) fn check_do_while(&mut self, test: &Expr, body: &Stmt) {
        let frames = self.open_frame();
        self.widen_loop_assignments(&Turn { test: Some(test), is_body_first: true, ..Turn::of(body) });
        let (turns, mut ends) = self.loop_body(frames, Vec::new(), body);
        self.meet(frames, &turns);
        self.check_condition(test);
        self.pass_failed(test);
        ends.push(self.state_since(frames));
        self.leave(frames, &ends);
    }

    /// Where the loop assigns last each variable its head declares.
    fn record_head_assignments(&mut self, looping: &ForStmt) {
        let Some(rtc_swc::ast::VarDeclOrExpr::VarDecl(var)) = &looping.init else { return };
        let last = crate::flow::last_assignments_of_loop(looping);
        for declarator in &var.decls {
            if let Pat::Ident(name) = &declarator.name
                && let Some(index) = self.lookup_local(&name.id.sym)
                && let Some(at) = last.get(&*name.id.sym)
            {
                self.declared.last_assigned.insert(index, *at);
            }
        }
    }

    /// A classic `for`: its declarations in their own scope, then the test, the body, which may not run, and the
    /// update.
    pub(crate) fn check_for(&mut self, looping: &ForStmt) {
        self.push_scope();
        match &looping.init {
            Some(rtc_swc::ast::VarDeclOrExpr::VarDecl(var)) => {
                self.hoist_decl(&rtc_swc::ast::Decl::Var(var.clone()));
                self.check_var(var);
            }
            Some(rtc_swc::ast::VarDeclOrExpr::UsingDecl(using)) => {
                self.hoist_decl(&rtc_swc::ast::Decl::Using(using.clone()));
                self.check_using(using);
            }
            Some(rtc_swc::ast::VarDeclOrExpr::Expr(expr)) => {
                self.check_expr(expr, None);
            }
            None => {}
        }
        self.record_head_assignments(looping);
        let frames = self.open_frame();
        let entry = self.state_since(frames);
        let (test, update) = (looping.test.as_deref(), looping.update.as_deref());
        self.widen_loop_assignments(&Turn { test, update, ..Turn::of(&looping.body) });
        let mut facts = Vec::new();
        let before = self.diagnostics.len();
        if let Some(test) = &looping.test {
            self.check_condition(test);
            facts = self.facts(test, true);
        }
        let in_test = before..self.diagnostics.len();
        let tested = self.state_since(frames);
        self.exits.dead |= looping.test.as_deref().is_some_and(|test| is_known(test, false));
        let given = looping.test.as_deref().map(|test| self.assigned_when(test, true)).unwrap_or_default();
        self.assign_all(&given);
        let (turns, mut ends) = self.loop_body(frames, facts, &looping.body);
        self.meet(frames, &turns);
        if let Some(update) = &looping.update {
            self.check_expr(update, None);
        }
        let head = [entry, self.state_since(frames)];
        self.forget_unknown_reads(in_test, &head[1..]);
        if let Some(test) = &looping.test {
            ends.push(self.test_failed(frames, &head, test, &tested));
        }
        self.leave(frames, &ends);
        self.pop_scope();
    }

    /// A `for…in`: its variable is a string, or a key of the type parameter the object is of.
    pub(crate) fn check_for_in(&mut self, looping: &ForInStmt) {
        if let ForHead::UsingDecl(using) = &looping.left {
            self.check_using_in_for_in(using);
        }
        self.check_for_in_head(&looping.left);
        let object = self.check_loop_source(&looping.left, &looping.right);
        self.check_for_in_object(object, looping.right.span());
        // The names of a type parameter's properties are its keys that are strings.
        let name = if matches!(self.types.get(object), Type::Param(_) | Type::Utility { .. }) {
            let keys = self.keyof(object);
            self.types.intersect(&[keys, well_known::STRING])
        } else {
            well_known::STRING
        };
        self.check_each(&looping.body, |c| match &looping.left {
            ForHead::VarDecl(var) => c.bind_loop_variable(var, name),
            // What an object of an unknown type names is unknown too.
            head @ ForHead::Pat(_) if object == well_known::ERROR => c.assign_loop_head(head, object),
            head @ ForHead::Pat(_) => c.assign_loop_head(head, name),
            ForHead::UsingDecl(_) => {}
        });
    }

    /// TS2491 for a head that takes a name apart: a `for…in` gives it a string.
    fn check_for_in_head(&mut self, head: &ForHead) {
        let pattern = match head {
            ForHead::VarDecl(var) => var.decls.first().map(|declarator| &declarator.name),
            ForHead::Pat(pattern) => Some(pattern.as_ref()),
            ForHead::UsingDecl(_) => None,
        };
        if let Some(pattern @ (Pat::Array(_) | Pat::Object(_))) = pattern {
            let message = "The left-hand side of a 'for...in' statement cannot be a destructuring pattern.";
            self.report_official(2491, pattern.span(), message.to_owned());
        }
    }

    /// TS2407 for a `for…in` over what has no properties to name.
    fn check_for_in_object(&mut self, object: TypeId, at: Span) {
        if object == well_known::NEVER || self.is_primitive(object) {
            let shown = self.types.display(object);
            let message = format!(
                "The right-hand side of a 'for...in' statement must be of type 'any', an object type or a type parameter, but here has type '{shown}'."
            );
            self.report_official(2407, at, message);
        }
    }

    /// A `for…of`: its variable takes the element type of what it iterates, and TS2488 when that is not iterable.
    pub(crate) fn check_for_of(&mut self, looping: &ForOfStmt) {
        // A `using` head binds its name as a `const` one does.
        let head = match &looping.left {
            ForHead::UsingDecl(using) => ForHead::VarDecl(Box::new(crate::using::as_const(using))),
            other => other.clone(),
        };
        let iterated = self.check_loop_source(&head, &looping.right);
        let iterated = self.known(&looping.right, iterated);
        self.check_iterated(iterated, looping.right.span(), looping.is_await);
        let element = if looping.is_await {
            self.record_delegation(iterated, (looping.span.lo, looping.right.span()), true);
            self.awaited_element(iterated)
        } else {
            self.element_of(iterated)
        };
        let element = self.opened_elements(&looping.left, &looping.right, element);
        self.check_each(&looping.body, |c| match &looping.left {
            ForHead::VarDecl(var) => c.bind_loop_variable(var, element),
            // An existing name or member the loop assigns.
            head @ ForHead::Pat(_) => c.assign_loop_head(head, element),
            ForHead::UsingDecl(using) => c.bind_loop_variable(&crate::using::as_const(using), element),
        });
    }

    /// The turns of a loop over some values, each of which `bind` gives a name. There may be none.
    fn check_each(&mut self, body: &Stmt, bind: impl FnOnce(&mut Self)) {
        let frames = self.open_frame();
        let entry = self.state_since(frames);
        self.widen_loop_assignments(&Turn::of(body));
        self.push_scope();
        bind(self);
        let (mut ends, breaks) = self.loop_body(frames, Vec::new(), body);
        self.pop_scope();
        ends.push(entry);
        ends.extend(breaks);
        self.leave(frames, &ends);
    }

    /// A `try`: the `catch` may start at any point of it, so it knows what holds before the `try` or after it; the
    /// `finally` runs after any of the two.
    pub(crate) fn check_try(&mut self, attempt: &TryStmt) {
        let frames = self.open_frame();
        let start = self.state_since(frames);
        self.check_block(&attempt.block.stmts);
        let mut ends = vec![self.state_since(frames)];
        let interrupted = |end: &FlowState| FlowState {
            assigned: start.assigned.clone(),
            dead: false,
            super_pending: start.super_pending,
            ..end.clone()
        };
        if let Some(handler) = &attempt.handler {
            self.meet(frames, &[start.clone(), interrupted(&ends[0])]);
            self.check_handler(handler);
            ends.push(self.state_since(frames));
        }
        let Some(finalizer) = &attempt.finalizer else { return self.leave(frames, &ends) };
        self.meet(frames, &ends);
        let normal = self.state_since(frames);
        let mut anywhere: Vec<FlowState> = ends.iter().map(interrupted).collect();
        anywhere.push(start.clone());
        self.meet(frames, &anywhere);
        self.check_block(&finalizer.stmts);
        let end = self.state_since(frames);
        // What the `finally` assigns holds over what the paths before it left.
        let mut names = Vec::new();
        finalizer.stmts.iter().for_each(|stmt| crate::flow::assigned_in(stmt, &mut names));
        let assigned = self.assigned_symbols(&names);
        let own = end.types.iter().filter(|(symbol, _)| assigned.contains(symbol));
        let after = FlowState {
            assigned: normal.assigned.iter().zip(&end.assigned).map(|(a, b)| *a || *b).collect(),
            types: normal.types.iter().chain(own).map(|(symbol, ty)| (*symbol, *ty)).collect(),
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
            if crate::check_decl::assigned_names(handler.body.stmts.iter()).iter().any(|n| *n == *binding.id.sym) {
                self.declared.reassigned.insert(index);
            }
            if let Some(at) = crate::flow::last_assignments(&handler.body.stmts).get(&*binding.id.sym) {
                self.declared.last_assigned.insert(index, *at);
            }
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

/// Whether `test` is the literal `true`, which makes a loop endless.
pub(crate) fn is_true(test: &Expr) -> bool {
    is_known(test, true)
}

/// Whether `test` is the literal `value`.
fn is_known(test: &Expr, value: bool) -> bool {
    matches!(crate::flow::unparenthesized(test), Expr::Lit(Lit::Bool(b)) if b.value == value)
}

fn is_typeof(discriminant: &Expr) -> bool {
    use rtc_swc::ast::UnaryOp;
    matches!(crate::flow::unparenthesized(discriminant), Expr::Unary(unary) if unary.op == UnaryOp::TypeOf)
}
