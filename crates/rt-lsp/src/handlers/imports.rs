//! The imports of a module in order: the packages first and then the files, by their name, without the names nobody
//! uses.

use std::ops::Range;

use rtc_diag::fix::apply;
use rtc_diag::{Edit, Source, Span};
use rtc_swc::ast::{ImportDecl, ImportSpecifier, ModuleDecl, ModuleItem};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::parse_file;

use crate::handlers::{bytes_of, difference};

/// The change that puts the imports of a file in order, without the names that `unused` takes away; none when they are
/// in order or the file does not parse.
#[must_use]
pub fn organized(source: &Source, file: usize, unused: &[Edit]) -> Option<Edit> {
    let ModuleKind::Source(kind) = classify(&source.path) else { return None };
    let used = apply(&source.text, unused)?.text;
    let module = parse_file(used.as_bytes(), kind).program?;
    let mut text = used.clone();
    for run in runs(&used, &module.body).into_iter().rev() {
        text.replace_range(run.place.clone(), &run.sorted(&used));
    }
    let ((start, end), new) = difference(&source.text, &text)?;
    Some(Edit { span: Span { file, start, end }, text: new.to_owned() })
}

/// Imports one after another with no empty line between them.
struct Run<'m> {
    place: Range<usize>,
    imports: Vec<(&'m ImportDecl, Range<usize>)>,
}

/// An import that only runs its module stays where it is, since the order may matter: it ends a run.
fn runs<'m>(text: &str, items: &'m [ModuleItem]) -> Vec<Run<'m>> {
    let mut runs: Vec<Run<'m>> = Vec::new();
    let mut open = false;
    for item in items {
        let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { break };
        let place = bytes_of(import);
        if import.specifiers.is_empty() {
            open = false;
            continue;
        }
        let near = |run: &&mut Run<'m>| !text[run.place.end..place.start].contains("\n\n");
        match runs.last_mut().filter(|_| open).filter(near) {
            Some(run) => {
                // The comments before an import go with it.
                let before = run.place.end..place.start;
                let start = text[before.clone()].find('\n').map_or(place.start, |line| before.start + line + 1);
                run.place.end = place.end;
                run.imports.push((import, start..place.end));
            }
            None => runs.push(Run { place: place.clone(), imports: vec![(import, place)] }),
        }
        open = true;
    }
    runs
}

impl Run<'_> {
    fn sorted(&self, text: &str) -> String {
        let key = |import: &ImportDecl| {
            let from = import.src.value.as_str().unwrap_or_default().to_owned();
            (from.starts_with('.'), from)
        };
        let mut imports: Vec<_> = self.imports.iter().collect();
        imports.sort_by_key(|(import, _)| key(import));
        let written: Vec<String> = imports.iter().map(|(import, place)| names_sorted(import, place, text)).collect();
        written.join("\n")
    }
}

/// The text of an import with the names between its braces in order; as it is when it has a comment there.
fn names_sorted(import: &ImportDecl, place: &Range<usize>, text: &str) -> String {
    let brought = import.specifiers.iter().filter_map(|specifier| match specifier {
        ImportSpecifier::Named(named) => Some(named),
        _ => None,
    });
    let own = &text[place.clone()];
    let places: Vec<Range<usize>> = brought.map(bytes_of).collect();
    let (Some(first), Some(last)) = (places.first(), places.last()) else { return own.to_owned() };
    let between = places.windows(2).map(|two| &text[two[0].end..two[1].start]);
    if between.clone().any(|between| between.contains('/')) {
        return own.to_owned();
    }
    let mut names: Vec<&str> = places.iter().map(|place| &text[place.clone()]).collect();
    names.sort_by_key(|name| name.trim_start_matches("type ").to_owned());
    let between: Vec<&str> = between.collect();
    let mut out = text[place.start..first.start].to_owned();
    for (at, name) in names.iter().enumerate() {
        out.push_str(name);
        out.push_str(between.get(at).copied().unwrap_or_default());
    }
    out + &text[last.end..place.end]
}
