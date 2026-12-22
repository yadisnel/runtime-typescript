//! `lint::test-skip`: a test that does not run.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::Expr;

use crate::module::{Module, bare};
use crate::names::member_name;
use crate::rules::library::calls;

/// The members that leave a test out, or the others.
const SKIPS: [&str; 7] = ["skip", "only", "todo", "fixme", "skipIf", "runIf", "failing"];

/// The calls that keep a test from running.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for (_, callee) in calls(module) {
        let Expr::Member(member) = bare(callee) else { continue };
        let Some(name) = member_name(&member.prop).filter(|name| SKIPS.contains(name)) else { continue };
        let registers = module.imported(&member.obj).is_some_and(|(from, _)| from == "rt:test");
        if registers || module.type_name(&member.obj) == "TestContext" {
            let message = format!("`{name}` keeps a test from running");
            out.push(module.finding(Code::LintTestSkip, message, callee_span(callee), "every test runs"));
        }
    }
}

fn callee_span(callee: &Expr) -> rtc_swc::common::Span {
    rtc_swc::common::Spanned::span(callee)
}
