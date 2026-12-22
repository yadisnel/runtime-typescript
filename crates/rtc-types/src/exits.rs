//! The statements control never goes past (007 FR-003): a `return`, a `throw`, an endless loop, and the call of a function
//! whose type says that it returns `never`.

use std::collections::HashSet;

use rtc_swc::ast::{Callee, Expr, Lit, MemberProp, Stmt, SwitchStmt};
use rtc_swc::common::{BytePos, Spanned};

use crate::binder::{Checker, SymbolKind};
use crate::intern::well_known;

/// Reads where control ends in the statements of a file whose calls are checked.
#[derive(Clone, Copy)]
pub(crate) struct Exits<'a> {
    never_calls: &'a HashSet<(usize, BytePos)>,
    file: usize,
}

impl Checker {
    /// Where control ends in the module being checked.
    pub(crate) fn exits(&self) -> Exits<'_> {
        Exits { never_calls: &self.declared.never_calls, file: self.file }
    }

    /// Records a call statement that never returns. As in the official compiler, the type of each name of the callee
    /// has to be written: a function that is known to throw only by its body ends nothing.
    pub(crate) fn record_never_call(&mut self, statement: &Expr) {
        let Expr::Call(call) = statement else { return };
        let Callee::Expr(callee) = &call.callee else { return };
        if self.ir.type_of(self.file, statement) == Some(well_known::NEVER) && self.has_written_type(callee) {
            self.declared.never_calls.insert((self.file, statement.span().lo));
        }
    }

    /// Whether a callee is a name, or names joined by dots, whose types the program writes.
    fn has_written_type(&self, callee: &Expr) -> bool {
        match callee {
            Expr::This(_) => true,
            Expr::Ident(name) => self.lookup(&name.sym).is_none_or(|index| {
                let index = self.symbols[index].alias.unwrap_or(index);
                self.symbols[index].kind != SymbolKind::Let && !self.declared.widening_consts.contains(&index)
            }),
            Expr::Member(member) => matches!(member.prop, MemberProp::Ident(_)) && self.has_written_type(&member.obj),
            _ => false,
        }
    }
}

impl Exits<'_> {
    fn is_never_call(self, expr: &Expr) -> bool {
        self.never_calls.contains(&(self.file, expr.span().lo))
    }

    /// Whether control never goes past one of `stmts`.
    pub(crate) fn any_leaves(self, stmts: &[Stmt]) -> bool {
        stmts.iter().any(|stmt| self.leaves(stmt))
    }

    /// Whether control never goes past `stmt`: it returns or throws on every path.
    fn leaves(self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Return(_) | Stmt::Throw(_) => true,
            Stmt::Expr(statement) => self.is_never_call(&statement.expr),
            Stmt::Block(block) => self.any_leaves(&block.stmts),
            Stmt::If(branch) => branch.alt.as_ref().is_some_and(|alt| self.leaves(&branch.cons) && self.leaves(alt)),
            Stmt::Labeled(labeled) => self.leaves(&labeled.body),
            Stmt::Try(attempt) => {
                let finally_leaves = attempt.finalizer.as_ref().is_some_and(|f| self.any_leaves(&f.stmts));
                let body_leaves = self.any_leaves(&attempt.block.stmts)
                    && attempt.handler.as_ref().is_none_or(|h| self.any_leaves(&h.body.stmts));
                finally_leaves || body_leaves
            }
            Stmt::Switch(switch) => self.switch_leaves(switch),
            // An endless loop that nothing breaks out of never lets control past it.
            Stmt::While(l) => is_true(&l.test) && !breaks_out(&l.body),
            Stmt::DoWhile(l) => is_true(&l.test) && !breaks_out(&l.body),
            Stmt::For(l) => l.test.as_deref().is_none_or(is_true) && !breaks_out(&l.body),
            _ => false,
        }
    }

    /// Whether a `switch` never lets control past it: it has a `default`, no `break` of its own, and its last clause
    /// leaves; earlier clauses either leave or fall through to the next.
    fn switch_leaves(self, switch: &SwitchStmt) -> bool {
        let has_default = switch.cases.iter().any(|case| case.test.is_none());
        let breaks = switch.cases.iter().any(|case| case.cons.iter().any(breaks_out));
        let last_leaves = switch.cases.last().is_some_and(|case| self.any_leaves(&case.cons));
        has_default && !breaks && last_leaves
    }

    /// Whether control never reaches the end of `stmts`.
    pub(crate) fn any_ends(self, stmts: &[Stmt]) -> bool {
        stmts.iter().any(|stmt| self.ends(stmt))
    }

    /// Whether control never reaches the statement after `stmt`: it returns, throws, breaks or continues on every
    /// path.
    pub(crate) fn ends(self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Return(_) | Stmt::Throw(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
            Stmt::Expr(statement) => self.is_never_call(&statement.expr),
            Stmt::Block(block) => self.any_ends(&block.stmts),
            Stmt::If(branch) => branch.alt.as_deref().is_some_and(|alt| self.ends(&branch.cons) && self.ends(alt)),
            Stmt::Labeled(labeled) => self.ends(&labeled.body),
            _ => false,
        }
    }
}

/// Whether `stmt` holds an unlabeled `break` that leaves the `switch` around it.
fn breaks_out(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Break(brk) => brk.label.is_none(),
        Stmt::Block(block) => block.stmts.iter().any(breaks_out),
        Stmt::If(branch) => breaks_out(&branch.cons) || branch.alt.as_deref().is_some_and(breaks_out),
        Stmt::Labeled(labeled) => breaks_out(&labeled.body),
        Stmt::Try(attempt) => {
            attempt.block.stmts.iter().any(breaks_out)
                || attempt.handler.as_ref().is_some_and(|h| h.body.stmts.iter().any(breaks_out))
                || attempt.finalizer.as_ref().is_some_and(|f| f.stmts.iter().any(breaks_out))
        }
        _ => false,
    }
}

/// Whether `test` is the literal `true`, which makes a loop endless.
pub(crate) fn is_true(test: &Expr) -> bool {
    matches!(test, Expr::Lit(Lit::Bool(b)) if b.value)
}
