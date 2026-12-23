//! Which end of a range each part is of.

use super::Part;
use crate::intl::number::Source;

/// The parts, each with the letter of its field, with their ends as ICU finds them: those from the first to the last
/// whose letter comes twice. `None` when no letter does.
pub(super) fn with_sources(parts: Vec<(Option<char>, Part)>) -> Option<Vec<(Source, Part)>> {
    let mut pairs = Vec::new();
    for (at, (letter, _)) in parts.iter().enumerate().filter(|(_, (letter, _))| letter.is_some()) {
        let again = parts.iter().enumerate().skip(at + 1).find(|(_, (other, _))| other == letter);
        pairs.extend(again.map(|(other, _)| (at, other)));
    }
    let start = pairs.iter().map(|pair| pair.0).min()?..=pairs.iter().map(|pair| pair.0).max()?;
    let end = pairs.iter().map(|pair| pair.1).min()?..=pairs.iter().map(|pair| pair.1).max()?;
    let mut sources: Vec<(Source, Part)> = Vec::new();
    let mut was_literal = false;
    for (at, (letter, part)) in parts.into_iter().enumerate() {
        let source = match at {
            at if start.contains(&at) => Source::Start,
            at if end.contains(&at) => Source::End,
            _ => Source::Shared,
        };
        match sources.last_mut() {
            Some((last, before)) if *last == source && was_literal && letter.is_none() => before.text += &part.text,
            _ => sources.push((source, part)),
        }
        was_literal = letter.is_none();
    }
    Some(sources)
}
