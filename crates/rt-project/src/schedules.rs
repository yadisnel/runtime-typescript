//! `job::bad-cron` (044 FR-019): a text given to `schedule` of `rt:http` that is known when the program is checked and is
//! no cron schedule. The zone of a schedule is read here too, for [`crate::zones`].

use rt_cron::Schedule;
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr, Prop, PropName, PropOrSpread};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;

use crate::text_names::{Misfit, Names};

/// The folders of the module and of what it exports.
const MODULES: [&str; 2] = ["rt:http/", JOBS];
/// The folder of the jobs themselves.
pub(crate) const JOBS: &str = "rt:jobs/";
const SCHEDULE: &str = "schedule";
/// The places of the arguments with the schedule and with the options.
const CRON: usize = 1;
const OPTIONS: usize = 3;

/// The texts that are no schedule, in the order of the program.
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
            self.out.extend(wrong(self.names, call));
        }
        walk_expr(self, expr);
    }
}

fn wrong(names: Names<'_>, call: &CallExpr) -> Option<Misfit> {
    if !is_call(names, call) || call.args.iter().take(CRON + 1).any(|argument| argument.spread.is_some()) {
        return None;
    }
    let written = &call.args.get(CRON)?.expr;
    let text = known_text(names.program, names.file, written)?;
    let error = Schedule::parse(&text).err()?;
    let message = format!("`{text}` is not a cron schedule: {error}");
    Some(Misfit { message, ..Misfit::at(Code::JobBadCron, names.file, written.span()) })
}

/// Whether `expr` is the function `schedule`.
pub(crate) fn is_schedule(names: Names<'_>, expr: &Expr) -> bool {
    let Some(symbol) = names.named(expr) else { return false };
    let symbol = &names.program.symbols[symbol];
    let module = names.program.module(symbol.file);
    symbol.name == SCHEDULE && module.is_some_and(|module| MODULES.iter().any(|folder| module.name.starts_with(folder)))
}

/// Whether `call` is one of `schedule`.
pub(crate) fn is_call(names: Names<'_>, call: &CallExpr) -> bool {
    matches!(&call.callee, Callee::Expr(callee) if is_schedule(names, callee))
}

/// What a call of `schedule` says of its zone.
pub(crate) enum Timezone<'a> {
    /// Nothing: it is UTC.
    Usual,
    Written(&'a Expr),
    /// The options are not written in the call.
    Unknown,
}

/// The zone in the options of a call of `schedule`.
pub(crate) fn timezone(call: &CallExpr) -> Timezone<'_> {
    if call.args.iter().any(|argument| argument.spread.is_some()) {
        return Timezone::Unknown;
    }
    let Some(options) = call.args.get(OPTIONS) else { return Timezone::Usual };
    let Expr::Object(options) = &*options.expr else { return Timezone::Unknown };
    let mut found = Timezone::Usual;
    for property in &options.props {
        let PropOrSpread::Prop(property) = property else { return Timezone::Unknown };
        let Prop::KeyValue(property) = &**property else { return Timezone::Unknown };
        match &property.key {
            PropName::Ident(name) if *name.sym == *"timezone" => found = Timezone::Written(&property.value),
            PropName::Ident(_) => {}
            _ => return Timezone::Unknown,
        }
    }
    found
}
