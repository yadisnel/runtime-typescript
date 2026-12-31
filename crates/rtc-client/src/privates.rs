//! Short names for the `#name` of the classes of a release build. Only the code of a class sees them, so nobody else has to
//! know.

use std::collections::HashMap;

use rtc_swc::ast::{Class, Expr, Ident, Module, PrivateName};
use rtc_syntax::walk_mut::{Change, change_module};

use crate::rename;

/// Shortens the private names of `module`.
pub(crate) fn shorten(module: &mut Module) {
    change_module(module, &mut Privates::default());
}

/// The names of the outermost class of those around: a class inside it has the same ones, so that it hides those that it
/// hid before and no other.
#[derive(Default)]
struct Privates {
    depth: usize,
    names: HashMap<String, String>,
}

impl Change for Privates {
    fn expr(&mut self, _expr: &mut Expr) {}

    fn enter_class(&mut self, _name: Option<&Ident>, _class: &Class) {
        self.depth += 1;
    }

    fn leave_class(&mut self) {
        self.depth -= 1;
        if self.depth == 0 {
            self.names.clear();
        }
    }

    fn private_name(&mut self, name: &mut PrivateName) {
        let next = self.names.len();
        let short = self.names.entry(name.name.to_string()).or_insert_with(|| rename::short(next));
        name.name = short.as_str().into();
    }
}
