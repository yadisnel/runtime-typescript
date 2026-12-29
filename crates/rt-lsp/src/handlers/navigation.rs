//! `textDocument/definition`, `typeDefinition`, `references` and `implementation`: from a name to the places of what it
//! names.

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;

use crate::handlers::UriOf;
use crate::language::{Asked, Checked};
use crate::members::Members;
use crate::message::object;
use crate::names::{Access, Mention, Place, Units};
use crate::overlay::{offset, range};
use crate::server::Refusal;
use crate::types::type_at;

/// The byte of the position of a request.
///
/// # Errors
///
/// When the parameters have no position.
pub fn position(asked: Asked<'_>, params: &Value) -> Result<u32, Refusal> {
    let index = LineIndex::new(&asked.project.sources[asked.source].text);
    params.get("position").and_then(|position| offset(&index, position)).ok_or_else(Refusal::parameters)
}

/// The names under the cursor of a request.
///
/// # Errors
///
/// When the parameters have no position.
pub fn mentions(asked: Asked<'_>, params: &Value) -> Result<Vec<Mention>, Refusal> {
    let offset = position(asked, params)?;
    Ok(asked.project.names().map(|names| names.at(asked.source, offset)).unwrap_or_default())
}

/// The `Location` of each place, each once.
fn locations(project: &Checked, places: impl IntoIterator<Item = Place>, uri: UriOf<'_>) -> Value {
    let mut places: Vec<Place> = places.into_iter().collect();
    places.sort_unstable();
    places.dedup();
    let one = |place: Place| {
        let index = LineIndex::new(&project.sources[place.source].text);
        let uri = uri(&project.paths[place.source]);
        object([("uri", uri.into()), ("range", range(&index, (place.start, place.end)))])
    };
    Value::Array(places.into_iter().map(one).collect())
}

/// `textDocument/definition`.
///
/// # Errors
///
/// When the parameters have no position.
pub fn definition(asked: Asked<'_>, params: &Value, uri: UriOf<'_>) -> Result<Value, Refusal> {
    let found = mentions(asked, params)?;
    let Some(names) = asked.project.names() else { return Ok(Value::Null) };
    Ok(locations(asked.project, found.iter().map(|mention| names.behind(mention.declared)), uri))
}

/// `textDocument/typeDefinition`: the declarations of the type of a value.
///
/// # Errors
///
/// When the parameters have no position.
pub fn type_definition(asked: Asked<'_>, params: &Value, uri: UriOf<'_>) -> Result<Value, Refusal> {
    let offset = position(asked, params)?;
    let Some(analysis) = &asked.project.analysis else { return Ok(Value::Null) };
    let units = Units::of(analysis);
    let places = units.0.get(&asked.source).and_then(|unit| {
        let ty = type_at(analysis, unit, offset)?;
        Some(Members::of(analysis, &units).declarations(unit, offset, ty))
    });
    Ok(locations(asked.project, places.unwrap_or_default(), uri))
}

/// `textDocument/references`.
///
/// # Errors
///
/// When the parameters have no position.
pub fn references(asked: Asked<'_>, params: &Value, uri: UriOf<'_>) -> Result<Value, Refusal> {
    let found = mentions(asked, params)?;
    let (Some(names), Some(mention)) = (asked.project.names(), found.first()) else { return Ok(Value::Null) };
    let context = params.get("context").and_then(|context| context.get("includeDeclaration"));
    let declarations = context.and_then(Value::as_bool).unwrap_or(true);
    let all = names.of_root(mention.root).filter(|other| declarations || other.access == Access::Use);
    Ok(locations(asked.project, all.map(|mention| mention.place), uri))
}

/// `textDocument/implementation`: the classes of an interface or of a class, or the members that give one again.
///
/// # Errors
///
/// When the parameters have no position.
pub fn implementation(asked: Asked<'_>, params: &Value, uri: UriOf<'_>) -> Result<Value, Refusal> {
    let found = mentions(asked, params)?;
    let Some(names) = asked.project.names() else { return Ok(Value::Null) };
    let mut places = Vec::new();
    for mention in found {
        let below = names.below(names.behind(mention.declared));
        let again = names.of_root(mention.root).filter(|other| other.access == Access::Declaration);
        let again = again.map(|other| other.place).filter(|place| *place != mention.root);
        let all: Vec<Place> = below.iter().copied().chain(again).collect();
        places.extend(if all.is_empty() { vec![names.behind(mention.declared)] } else { all });
    }
    Ok(locations(asked.project, places, uri))
}
