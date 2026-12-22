//! `lint::unreachable`: code after a statement that leaves its block.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Decl, Stmt};
use rtc_swc::common::{Span, Spanned};

use crate::module::Module;

/// The statements that no path reaches, one finding per block.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for list in &module.nodes.lists {
        let Some(at) = list.iter().position(|stmt| leaves(stmt)) else { continue };
        let dead: Vec<Span> = list[at + 1..].iter().filter(|stmt| runs(stmt)).copied().map(Spanned::span).collect();
        if let (Some(first), Some(last)) = (dead.first(), dead.last()) {
            let span = Span { lo: first.lo, hi: last.hi };
            let found = module.finding(Code::LintUnreachable, "this code never runs", span, "never reached");
            out.push(found.label(module.place(list[at].span()), "the program leaves here"));
        }
    }
}

/// Whether the program never goes on after a statement.
fn leaves(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(_) | Stmt::Throw(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
        Stmt::Block(block) => block.stmts.iter().any(leaves),
        Stmt::If(branch) => leaves(&branch.cons) && branch.alt.as_deref().is_some_and(leaves),
        Stmt::Try(attempt) => {
            let ends = |stmts: &[Stmt]| stmts.iter().any(leaves);
            attempt.finalizer.as_ref().is_some_and(|block| ends(&block.stmts))
                || (ends(&attempt.block.stmts)
                    && attempt.handler.as_ref().is_none_or(|handler| ends(&handler.body.stmts)))
        }
        _ => false,
    }
}

/// Whether a statement does something where it is: a function and a type are there from the start of the block.
const fn runs(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty(_) => false,
        Stmt::Decl(decl) => matches!(decl, Decl::Var(_) | Decl::Class(_) | Decl::TsEnum(_) | Decl::Using(_)),
        _ => true,
    }
}
