//! `lint::no-console`: `console` in the code of the application.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;

use crate::module::Module;

/// The uses of `console` outside `src/main.ts`, the scripts and the tests.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let path = module.file.path;
    if path == "src/main.ts" || path.starts_with("scripts/") || module.is_test() {
        return;
    }
    for expr in &module.nodes.exprs {
        if let Expr::Member(member) = expr
            && module.is_global(&member.obj, "console")
        {
            let message = "the application writes with `console`";
            out.push(module.finding(Code::LintNoConsole, message, member.obj.span(), "use `rt:log`"));
        }
    }
}
