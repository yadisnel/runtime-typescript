//! The messages of `rt:i18n`: `i18n::syntax` for a text that is no message, `i18n::missing-key` for a text that
//! a translation lacks, and `i18n::placeholder` for a placeholder that the base locale or a call does not have.

mod in_islands;
mod trees;

use std::collections::{BTreeMap, BTreeSet};

use rt_std_text::message::{Placeholder, Takes, placeholders};
use rtc_analysis::templates::known_text;
use rtc_diag::Code;
use rtc_swc::ast::{CallExpr, Callee, Expr};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{Visit, walk_expr, walk_module};
use rtc_types::Checked;
use rtc_types::intern::TypeId;

use crate::text_names::{Field, Misfit, field, is_no_number};
use trees::{DEFINE, Reader, Text, Tree, own, values};

pub(crate) use in_islands::{Extracted, TextFile, extracted};

/// What the messages of the project have wrong, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let program = &checked.program;
    let values = values(program);
    let reader = Reader { program, values: &values };
    let mut finder = Finder { reader, file: 0, out: Vec::new(), calls: Vec::new() };
    for (file, module) in own(program) {
        finder.file = file;
        walk_module(&mut finder, module);
    }
    let Finder { mut out, calls, .. } = finder;
    for call in calls {
        out.extend(call.problems(checked));
    }
    out
}

/// A call that gives the text of a key that is known.
struct Translation {
    place: Misfit,
    wanted: BTreeSet<Placeholder>,
    /// The type of the variables, when the call gives them.
    given: Option<TypeId>,
}

impl Translation {
    fn problems(&self, checked: &mut Checked) -> Vec<Misfit> {
        let types = &mut checked.program.types;
        let mut out = Vec::new();
        for Placeholder { name, takes } in &self.wanted {
            let message = match field(types, self.given, name) {
                Field::Missing => {
                    Some(format!("the message has the placeholder `{name}`, and the call does not give it"))
                }
                Field::Of(ty) if *takes == Takes::Number => {
                    let is_other = types.members(ty).into_iter().all(|member| is_no_number(types, member));
                    is_other.then(|| {
                        format!("`{name}` is a number in the message, and here it is of type `{}`", types.display(ty))
                    })
                }
                Field::Unknown | Field::Of(_) => None,
            };
            out.extend(message.map(|message| Misfit { message, ..self.place.clone() }));
        }
        out
    }
}

struct Finder<'p, 'v> {
    reader: Reader<'p, 'v>,
    file: usize,
    out: Vec<Misfit>,
    calls: Vec<Translation>,
}

impl<'a> Visit<'a> for Finder<'_, '_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            if self.reader.calls_function(self.file, call, DEFINE) {
                self.definition(call);
            } else if let Some(translation) = self.translation(call) {
                self.calls.push(translation);
            }
        }
        walk_expr(self, expr);
    }
}

impl Finder<'_, '_> {
    fn definition(&mut self, call: &CallExpr) {
        let Some((base, translations)) = self.reader.trees(self.file, call) else { return };
        let wanted = self.read(&base);
        for (locale, place, tree) in &translations {
            let found = self.read(tree);
            for (path, placeholders) in &found {
                let known = wanted.get(path);
                let names: BTreeSet<&str> = known.into_iter().flatten().map(|one| one.name.as_str()).collect();
                let more = placeholders.iter().find(|one| known.is_some() && !names.contains(one.name.as_str()));
                if let Some(more) = more {
                    let text = &tree.texts[path];
                    let message = format!("the message `{path}` of the base locale has no placeholder `{}`", more.name);
                    let at = Misfit::at(Code::I18nPlaceholder, text.file, text.span);
                    self.out.push(Misfit { message, ..at });
                }
            }
            for path in base.texts.keys().filter(|path| !tree.is_open && !tree.texts.contains_key(*path)) {
                let message = format!("the locale `{locale}` has no message `{path}`");
                self.out.push(Misfit { message, ..place.clone() });
            }
        }
    }

    /// The placeholders of each text of `tree` that is a message, and an error for the others.
    fn read(&mut self, tree: &Tree) -> BTreeMap<String, Vec<Placeholder>> {
        let mut found = BTreeMap::new();
        for (path, Text { file, span, message: text }) in &tree.texts {
            match placeholders(text) {
                Ok(all) => {
                    found.insert(path.clone(), all);
                }
                Err(error) => {
                    let at = Misfit::at(Code::I18nSyntax, *file, *span);
                    self.out.push(Misfit { message: error.0, ..at });
                }
            }
        }
        found
    }

    /// A call that gives a text, whose messages and key are known.
    fn translation(&self, call: &CallExpr) -> Option<Translation> {
        let (Reader { program, .. }, file) = (self.reader, self.file);
        let Callee::Expr(callee) = &call.callee else { return None };
        let (of, messages) = self.reader.translated(file, callee)?;
        let key = known_text(program, file, &call.args.first()?.expr)?;
        let (base, translations) = self.reader.trees(of, messages)?;
        let trees = translations.iter().map(|(_, _, tree)| tree).chain([&base]);
        let texts = trees.filter_map(|tree| tree.texts.get(&key));
        let wanted = texts.filter_map(|text| placeholders(&text.message).ok()).flatten().collect();
        let given = call.args.get(1);
        let ty = match given {
            Some(given) => Some(program.type_of(file, &given.expr)?),
            None => None,
        };
        let place = given.map_or(call.span, |given| given.expr.span());
        Some(Translation { place: Misfit::at(Code::I18nPlaceholder, file, place), wanted, given: ty })
    }
}
