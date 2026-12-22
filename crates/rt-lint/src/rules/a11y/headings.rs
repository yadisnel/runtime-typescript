//! `lint::a11y-heading-order`: a heading more than one level under the one before it.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::JSXElement;
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};

use super::element::{Tag, tag};
use crate::module::Module;

/// The headings that skip a level.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    walk::walk_module(&mut Headings { module, out, depth: 0, last: None }, module.ast);
}

struct Headings<'m, 'a, 'o> {
    module: &'m Module<'a>,
    out: &'o mut Vec<Diagnostic>,
    depth: usize,
    /// The level of the heading before, when it is known.
    last: Option<u8>,
}

fn level(tag: &str) -> Option<u8> {
    let digit = tag.strip_prefix('h')?.parse().ok()?;
    (1..=6).contains(&digit).then_some(digit)
}

impl<'a> Visit<'a> for Headings<'_, 'a, '_> {
    fn jsx(&mut self, element: &'a JSXElement) {
        let tag = tag(self.module, element);
        // Each tree starts again, and so does what comes after a component, which may have headings.
        if self.depth == 0 || tag == Tag::Component {
            self.last = None;
        }
        if let Tag::Html(name) = tag
            && let Some(level) = level(name)
        {
            if let Some(last) = self.last.filter(|last| level > last + 1) {
                let message = format!("`<{name}>` comes after `<h{last}>`");
                let label = format!("write `<h{}>`", last + 1);
                let place = element.opening.name.span();
                self.out.push(self.module.finding(Code::LintA11yHeadingOrder, message, place, &label));
            }
            self.last = Some(level);
        }
        self.depth += 1;
        walk::walk_jsx(self, element);
        self.depth -= 1;
        if tag == Tag::Component {
            self.last = None;
        }
    }
}
