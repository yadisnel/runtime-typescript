//! The names of the library of TypeScript that rt does not have (003 FR-004): a program that names one gets
//! `strict::missing-library`, with what takes its place when there is something.

use rtc_swc::ast::Ident;

use crate::binder::Checker;
use crate::builtins::{lib_type, lib_value};

/// The code of the rule.
pub(crate) const MISSING: &str = "strict::missing-library";

/// The types the checker makes itself, which no declaration of the library is read for, besides the utility types.
const MODELLED: [&str; 4] = ["Array", "Function", "Object", "ReadonlyArray"];

/// The values that a rule of their own rejects.
const RULED: [&str; 6] = ["Function", "Proxy", "Reflect", "escape", "eval", "unescape"];

/// What to use in place of a name that has something in its place.
const INSTEAD: [(&str, &str); 5] = [
    ("BroadcastChannel", "import 'channel' from 'rt:core'"),
    ("EventSource", "import 'EventSource' from 'rt:sse'"),
    ("Intl", "import 'rt:i18n'"),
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

impl Checker {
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
