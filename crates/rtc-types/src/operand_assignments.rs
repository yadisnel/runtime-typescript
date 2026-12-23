//! What an operand that may not run assigns (007 FR-005): after `c && (x = 1)` the variable `x` may have nothing, and
//! where the whole is true it has its value. Each operand is checked apart, what it assigns is kept with it, and the
//! branch that a test leads to takes it back.

use rtc_swc::ast::{BinExpr, BinaryOp, CondExpr, Expr, Function, OptChainBase, OptChainExpr, UnaryOp};
use rtc_swc::common::{BytePos, Spanned};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::walk::{Visit, walk_expr};

/// Where an operand is: its file, and where it starts and ends.
pub(crate) type OperandPlace = (usize, BytePos, BytePos);

/// The variables that both lists have.
fn in_both(first: &[usize], second: &[usize]) -> Vec<usize> {
    first.iter().copied().filter(|symbol| second.contains(symbol)).collect()
}

/// Whether `expr` assigns something where it is, and not in a function it makes.
fn assigns(expr: &Expr) -> bool {
    struct Assigns(bool);
    impl<'a> Visit<'a> for Assigns {
        fn expr(&mut self, expr: &'a Expr) {
            self.0 |= matches!(expr, Expr::Assign(_));
            if !self.0 && !matches!(expr, Expr::Arrow(_)) {
                walk_expr(self, expr);
            }
        }

        fn function(&mut self, _: &'a Function) {}
    }
    let mut found = Assigns(false);
    found.expr(expr);
    found.0
}

impl Checker {
    pub(crate) fn operand_place(&self, operand: &Expr) -> OperandPlace {
        let span = operand.span();
        (self.file, span.lo, span.hi)
    }

    /// Checks `operand`, which may not run, where the variables `given` have been assigned. What it assigns is assigned
    /// in it alone.
    pub(crate) fn on_operand<T>(&mut self, operand: &Expr, given: &[usize], check: impl FnOnce(&mut Self) -> T) -> T {
        if given.is_empty() && !assigns(operand) {
            return check(self);
        }
        let before = self.assigned_now();
        self.assign_all(given);
        let checked = check(self);
        let after = self.assigned_now();
        let assigned = before.iter().zip(&after).enumerate().filter(|(_, (before, after))| **after && !**before);
        let assigned: Vec<usize> = assigned.map(|(symbol, _)| symbol).collect();
        self.restore_assigned_now(&before);
        self.declared.operand_assignments.insert(self.operand_place(operand), assigned);
        checked
    }

    /// Takes the variables `symbols` as assigned from here on.
    pub(crate) fn assign_all(&mut self, symbols: &[usize]) {
        for symbol in symbols {
            self.set_assigned(*symbol, true);
        }
    }

    /// The variables that the operands of `test`, already checked, have assigned where it is true, or false. Those that it
    /// assigns in any case are assigned already.
    pub(crate) fn assigned_when(&self, test: &Expr, truthy: bool) -> Vec<usize> {
        match unparenthesized(test) {
            Expr::Unary(unary) if unary.op == UnaryOp::Bang => self.assigned_when(&unary.arg, !truthy),
            Expr::Bin(binary) => self.assigned_by_operands(binary, truthy),
            Expr::Seq(sequence) => {
                sequence.exprs.last().map(|last| self.assigned_when(last, truthy)).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    fn assigned_by_operands(&self, binary: &BinExpr, truthy: bool) -> Vec<usize> {
        // The value of `left` that makes the right operand run.
        let Some(runs) = runs_when(binary.op) else { return Vec::new() };
        let mut ran =
            self.declared.operand_assignments.get(&self.operand_place(&binary.right)).cloned().unwrap_or_default();
        ran.extend(self.assigned_when(&binary.right, truthy));
        if truthy == runs { ran } else { in_both(&self.assigned_when(&binary.left, truthy), &ran) }
    }

    /// The variables assigned where the right operand of `binary` starts.
    pub(crate) fn assigned_by_left(&self, binary: &BinExpr) -> Vec<usize> {
        runs_when(binary.op).map(|runs| self.assigned_when(&binary.left, runs)).unwrap_or_default()
    }

    /// After both branches of `cond` were checked, takes what both assign as assigned.
    pub(crate) fn assign_from_branches(&mut self, cond: &CondExpr) {
        let of = |branch: &Expr| self.declared.operand_assignments.get(&self.operand_place(branch));
        if let (Some(first), Some(second)) = (of(&cond.cons), of(&cond.alt)) {
            let both = in_both(first, second);
            self.assign_all(&both);
        }
    }

    /// Checks an optional chain, whose links after the first `?.` may not run.
    pub(crate) fn on_chain<T>(&mut self, whole: &Expr, chain: &OptChainExpr, check: impl FnOnce(&mut Self) -> T) -> T {
        let base = first_link(chain);
        if !assigns(whole) {
            return check(self);
        }
        let before = self.assigned_now();
        let checked = check(self);
        let mut names = Vec::new();
        crate::flow::assigned_in_expr(base, &mut names);
        let always = self.assigned_symbols(&names);
        for (symbol, assigned) in before.iter().enumerate() {
            if !assigned && self.symbols[symbol].assigned && !always.contains(&symbol) {
                self.set_assigned(symbol, false);
            }
        }
        checked
    }
}

/// The value of the left operand of `op` that makes the right one run; none for an operator whose operands always run.
/// `??` runs it for a value that is false in any case.
fn runs_when(op: BinaryOp) -> Option<bool> {
    match op {
        BinaryOp::LogicalAnd => Some(true),
        BinaryOp::LogicalOr | BinaryOp::NullishCoalescing => Some(false),
        _ => None,
    }
}

/// What an optional chain reads before its first `?.`.
fn first_link(chain: &OptChainExpr) -> &Expr {
    let mut current: &Expr = match chain.base.as_ref() {
        OptChainBase::Member(member) => &member.obj,
        OptChainBase::Call(call) => &call.callee,
    };
    let mut first = current;
    loop {
        current = match unparenthesized(current) {
            Expr::Member(member) => &member.obj,
            Expr::Call(call) => match &call.callee {
                rtc_swc::ast::Callee::Expr(callee) => callee,
                _ => return first,
            },
            Expr::OptChain(inner) => {
                first = match inner.base.as_ref() {
                    OptChainBase::Member(member) => &member.obj,
                    OptChainBase::Call(call) => &call.callee,
                };
                first
            }
            _ => return first,
        };
    }
}
