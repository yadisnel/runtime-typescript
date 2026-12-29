//! `time::bad-duration` (028 FR-006): a text given to `Duration.parse` of `rt:time` that is known when the program is
//! checked and is no duration.

use rt_std_time::duration::{DurationError, parse};
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, MemberExpr, MemberProp};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;

use crate::text_names::{Misfit, Names};

/// The folder of the module: the name that a program imports is an export of `mod.ts`.
const MODULE: &str = "rt:time/";
const CLASS: &str = "Duration";
const PARSE: &str = "parse";

/// The texts that are no duration, in the order of the program.
pub(crate) fn misfits(checked: &Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let mut out = Vec::new();
    for module in program.modules.iter().filter(|module| !module.name.starts_with("rt:")) {
        let mut finder = Finder { names: Names { program, file: module.file }, out: &mut out };
        walk_module(&mut finder, &module.ast);
    }
    out
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    out: &'o mut Vec<Misfit>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            self.out.extend(self.wrong(call));
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn wrong(&self, call: &CallExpr) -> Option<Misfit> {
        let Names { program, file } = self.names;
        let Callee::Expr(callee) = &call.callee else { return None };
        let Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) = &**callee else { return None };
        let class = &program.symbols[self.names.named(obj)?];
        let is_it = *name.sym == *PARSE
            && class.name == CLASS
            && program.module(class.file).is_some_and(|module| module.name.starts_with(MODULE));
        let written = call.args.first().filter(|arg| is_it && arg.spread.is_none())?;
        let text = known_text(program, file, &written.expr)?;
        let message = match parse(&text).err()? {
            DurationError::Syntax => format!("`{text}` is not a duration"),
            DurationError::Range => format!("`{text}` does not fit in 64 bits of nanoseconds"),
        };
        Some(Misfit { message, ..Misfit::at(Code::TimeBadDuration, file, written.expr.span()) })
    }
}
