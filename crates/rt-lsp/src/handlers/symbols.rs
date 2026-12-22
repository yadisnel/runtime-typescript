//! `textDocument/documentSymbol` and `workspace/symbol`: what the modules declare.

use rt_json_core::Value;
use rtc_diag::Origin;
use rtc_diag::source_map::LineIndex;

use crate::handlers::UriOf;
use crate::language::{Asked, Checked};
use crate::message::object;
use crate::names::Place;
use crate::outline::{Declaration, What, declarations};
use crate::overlay::range;
use crate::server::Refusal;

/// What a source declares out of its functions.
fn declared(project: &Checked, source: usize) -> Vec<Declaration> {
    let analysis = project.analysis.as_ref();
    let module = analysis.and_then(|analysis| {
        let file = analysis.typed.iter().position(|of| *of == source)?;
        analysis.checked.program.module(file)
    });
    let all = module.map(|module| declarations(source, &module.ast)).unwrap_or_default();
    all.into_iter().filter(|one| one.depth == 0 && one.what != What::Parameter).collect()
}

fn holds(outer: Place, inner: Place) -> bool {
    outer != inner && outer.start <= inner.start && inner.end <= outer.end
}

/// The symbols of a list in the order of the text, each with those inside it.
fn tree(index: &LineIndex<'_>, list: &[Declaration]) -> Value {
    let mut out = Vec::new();
    let mut rest = list;
    while let Some((first, after)) = rest.split_first() {
        let inside = after.iter().take_while(|one| holds(first.whole, one.whole)).count();
        let (children, next) = after.split_at(inside);
        let bytes = |place: Place| range(index, (place.start, place.end));
        out.push(object([
            ("name", first.name.as_str().into()),
            ("kind", first.what.symbol().into()),
            ("range", bytes(first.whole)),
            ("selectionRange", bytes(first.place)),
            ("children", tree(index, children)),
        ]));
        rest = next;
    }
    Value::Array(out)
}

/// `textDocument/documentSymbol`.
///
/// # Errors
///
/// None; the type is that of the handlers.
pub fn of_document(asked: Asked<'_>, _: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let index = LineIndex::new(&asked.project.sources[asked.source].text);
    Ok(tree(&index, &declared(asked.project, asked.source)))
}

/// Whether a name has the letters of a query in their order, in any case.
fn fits(name: &str, query: &str) -> bool {
    let mut letters = name.chars().flat_map(char::to_lowercase);
    query.chars().flat_map(char::to_lowercase).all(|wanted| letters.any(|letter| letter == wanted))
}

/// `workspace/symbol`: the declarations of the modules of a project whose name fits a query.
#[must_use]
pub fn of_project(project: &Checked, query: &str, uri: UriOf<'_>) -> Vec<Value> {
    let own = (0..project.sources.len()).filter(|source| project.sources[*source].origin == Origin::Project);
    let of_source = |source: usize| {
        let index = LineIndex::new(&project.sources[source].text);
        let found = declared(project, source).into_iter().filter(|one| fits(&one.name, query));
        let shown = found.map(|one| {
            let place = range(&index, (one.place.start, one.place.end));
            let location = object([("uri", uri(&project.paths[source]).into()), ("range", place)]);
            object([("name", one.name.into()), ("kind", one.what.symbol().into()), ("location", location)])
        });
        shown.collect::<Vec<_>>()
    };
    own.flat_map(of_source).collect()
}

#[cfg(test)]
mod tests {
    use super::fits;

    #[test]
    fn a_name_fits_the_letters_of_a_query_in_order() {
        assert!(fits("parseConfig", "pc") && fits("parseConfig", "CONF") && fits("parseConfig", ""));
        assert!(!fits("parseConfig", "gp") && !fits("a", "aa"));
    }
}
