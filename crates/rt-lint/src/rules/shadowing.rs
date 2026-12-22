//! `lint::shadowing`: a name that hides another of the same function.

use rtc_diag::{Code, Diagnostic};

use crate::module::Module;

/// The names that hide another one.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for binding in &module.names.bindings {
        if let Some(hidden) = module.names.hidden(binding) {
            let message = format!("`{}` hides another `{}` of the same function", binding.name, binding.name);
            let found = module.finding(Code::LintShadowing, message, binding.span, "this one hides it");
            out.push(found.label(module.place(hidden.span), "the hidden one"));
        }
    }
}
