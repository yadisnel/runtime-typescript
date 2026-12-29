//! `asset::css-class` (045 FR-004): a class that a component reads from a CSS module and the sheet does not have.

use rtc_assets::module::{Kind, kind};
use rtc_diag::Code;
use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::codes::{IMPLICIT_ANY, NO_PROPERTY};
use rtc_types::{Checked, Diagnostic};

use crate::text_names::{Misfit, Names};

/// What the checker says of a property that a type does not have, by its name or between brackets.
const CODES: [&str; 2] = [NO_PROPERTY, IMPLICIT_ANY];

/// The classes that no sheet has. The errors of types that they give go away, and so do all those of a file that
/// `is_broken`, whose sheet has a problem of its own.
pub(crate) fn misfits(checked: &mut Checked, is_broken: impl Fn(usize) -> bool) -> Vec<Misfit> {
    let Checked { program, diagnostics, .. } = checked;
    let mut out = Vec::new();
    for module in &program.modules {
        let wrong = diagnostics.iter().filter(|one| one.file == module.file && CODES.contains(&one.code));
        let wrong: Vec<&Diagnostic> = wrong.collect();
        if !wrong.is_empty() {
            let mut finder = Finder { names: Names { program, file: module.file }, wrong, out: &mut out };
            walk_module(&mut finder, &module.ast);
        }
    }
    diagnostics.retain(|one| {
        let is_it = |(_, misfit): &(usize, Misfit)| {
            misfit.file == one.file && misfit.at.start < one.end && one.start < misfit.at.end
        };
        !(CODES.contains(&one.code) && out.iter().any(is_it))
    });
    out.into_iter().filter(|(sheet, _)| !is_broken(*sheet)).map(|(_, misfit)| misfit).collect()
}

struct Finder<'p, 'o> {
    names: Names<'p>,
    wrong: Vec<&'p Diagnostic>,
    /// The file of each sheet and what it does not have.
    out: &'o mut Vec<(usize, Misfit)>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Member(member) = expr {
            self.out.extend(self.missing(member));
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn missing(&self, member: &MemberExpr) -> Option<(usize, Misfit)> {
        let (class, at): (String, Span) = match &member.prop {
            MemberProp::Ident(name) => (name.sym.to_string(), name.span),
            MemberProp::Computed(name) => match &*name.expr {
                Expr::Lit(Lit::Str(text)) => (text.value.to_string_lossy().into_owned(), name.expr.span()),
                _ => return None,
            },
            MemberProp::PrivateName(_) => return None,
        };
        let whole = Misfit::at(Code::AssetCssClass, self.names.file, member.span());
        self.wrong.iter().find(|one| whole.at.start <= one.start && one.end <= whole.at.end)?;
        let program = self.names.program;
        let sheet = program.module(program.symbols[self.names.named(&member.obj)?].file)?;
        if kind(&sheet.name) != Kind::Classes {
            return None;
        }
        let message = format!("`{}` has no class `{class}`", sheet.name.rsplit('/').next().unwrap_or(&sheet.name));
        Some((sheet.file, Misfit { message, ..Misfit::at(Code::AssetCssClass, self.names.file, at) }))
    }
}
