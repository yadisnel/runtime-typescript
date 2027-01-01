//! The names of the library of TypeScript that rt does not have: a program that names one gets
//! `strict::missing-library`, with what takes its place when there is something.

use rtc_swc::ast::{Expr, ExprOrSpread, Ident};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::builtins::{lib_type, lib_value};
use crate::strict_rules::{Rules, strip};

/// The code of the rule.
pub(crate) const MISSING: &str = "strict::missing-library";

/// The types the checker makes itself, which no declaration of the library is read for, besides the utility types.
const MODELLED: [&str; 2] = ["Function", "Object"];

/// The values that a rule of their own rejects.
const RULED: [&str; 6] = ["Function", "Proxy", "Reflect", "escape", "eval", "unescape"];

/// The class whose type the library needs for `ArrayBufferLike`, and whose objects rt does not have (JD-137).
const SHARED: &str = "SharedArrayBuffer";

/// What to use in place of a name that has something in its place.
const INSTEAD: [(&str, &str); 4] = [
    ("BroadcastChannel", "import 'channel' from 'rt:core'"),
    ("EventSource", "import 'EventSource' from 'rt:sse'"),
    ("WebSocket", "import 'WebSocket' from 'rt:ws'"),
    ("XMLHttpRequest", "use 'fetch'"),
];

/// Whether rt has no type for the type `name` of the library.
pub(crate) fn is_missing_type(name: &str) -> bool {
    lib_type(name)
        && !MODELLED.contains(&name)
        && !crate::utility_types::is_utility_name(name)
        && !crate::library::declares(name)
}

/// Reports `SharedArrayBuffer` read as a value.
pub(crate) fn shared_rule(rules: &mut Rules<'_>, expr: &Expr) {
    if rules.is_global(expr, SHARED) {
        let message = format!("rt does not have '{SHARED}' of the library of TypeScript");
        let instead = "use 'ArrayBuffer', and send it to another core through a 'channel' of 'rt:core'";
        rules.emit_at(MISSING, strip(expr).span(), message, instead.to_owned());
    }
}

impl Checker {
    /// The arguments of `new callee(…)` when nothing tells the parameters. Those of a class of the library that rt does not
    /// have, as `Proxy`, have types that TypeScript knows: the error is the one of the class.
    pub(crate) fn check_untold_arguments(&mut self, callee: &Expr, args: &[ExprOrSpread]) {
        let reported = self.diagnostics.len();
        for arg in args {
            self.check_expr(&arg.expr, None);
        }
        let is_missing = matches!(crate::flow::unparenthesized(callee), Expr::Ident(name)
            if lib_value(&name.sym) && self.lookup(&name.sym).is_none());
        if is_missing {
            let found = self.diagnostics.split_off(reported);
            self.diagnostics.extend(found.into_iter().filter(|found| found.code != crate::codes::IMPLICIT_ANY));
        }
    }

    /// Reports a type or a value of the library that rt does not have.
    pub(crate) fn report_missing(&mut self, name: &Ident) {
        let shown = &*name.sym;
        let instead = INSTEAD.iter().find(|(missing, _)| *missing == shown).map(|(_, instead)| (*instead).to_owned());
        let message = format!("rt does not have '{shown}' of the library of TypeScript");
        self.report_labelled(MISSING, 0, name.span, (message, instead.unwrap_or_default()));
    }

    /// Reports the value `name` of the library, which nothing declares, unless a rule of its own rejects it.
    pub(crate) fn report_missing_value(&mut self, name: &Ident) {
        if lib_value(&name.sym) && !RULED.contains(&&*name.sym) {
            self.report_missing(name);
        }
    }
}
