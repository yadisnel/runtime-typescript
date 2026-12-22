//! The accessibility rules (063 FR-007): what the HTML of the JSX of a module will lack. An attribute that arrives with
//! a spread (`{...props}`) is not known, and what depends on it gives no finding.

mod aria;
mod element;
mod focus;
mod headings;
mod naming;
mod roles;

use rtc_diag::Diagnostic;

use crate::module::Module;
use element::Tree;

/// Every accessibility rule over the elements of a module.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let tree = Tree::of(module);
    for rule in [
        naming::image_text,
        naming::control_labels,
        naming::names,
        naming::captions,
        naming::language,
        focus::clicks,
        focus::positions,
        focus::auto_focus,
        aria::check,
    ] {
        rule(&tree, out);
    }
    headings::check(module, out);
}
