//! `lint::catch-ignore`: an error that disappears.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Expr, Stmt};
use rtc_swc::common::{Span, Spanned};

use crate::module::{Module, bare, does_nothing, first_word};
use crate::names::member_name;
use crate::rules::library::calls;

const LABEL: &str = "the error disappears here";

/// The `catch` blocks and the `.catch(…)` functions that do nothing.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let mut report = |span: Span| {
        out.push(module.finding(Code::LintCatchIgnore, "nothing is done with the error", span, LABEL));
    };
    for handler in &module.nodes.catches {
        if handler.body.stmts.iter().all(|stmt| matches!(stmt, Stmt::Empty(_))) {
            report(first_word(handler.span, "catch"));
        }
    }
    for (call, callee) in calls(module) {
        let Expr::Member(member) = bare(callee) else { continue };
        if let (Some("catch"), Some(function)) = (member_name(&member.prop), call.args.first())
            && does_nothing(&function.expr)
            && module.is_promise(&member.obj)
        {
            report(function.expr.span());
        }
    }
}
