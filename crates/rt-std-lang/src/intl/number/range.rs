//! A range of numbers, `3–5 €` (ECMA-402 `PartitionNumberRangePattern`), with what both ends share written once.

use super::{Around, Layers, Number, NumberFormat, Part, PartKind, joined};

/// Which end of the range a part is of: `source` of `formatRangeToParts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The start.
    Start,
    /// The end.
    End,
    /// Both.
    Shared,
}

impl Source {
    /// Its name in ECMA-402.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Source::Start => "startRange",
            Source::End => "endRange",
            Source::Shared => "shared",
        }
    }
}

impl NumberFormat<'_> {
    /// The parts of the range between two numbers that are not `NaN`. Two that are shown the same are written once,
    /// with the sign of what is approximate.
    #[must_use]
    pub fn range_parts(&self, start: &Number, end: &Number) -> Vec<(Source, Part)> {
        let (from, to) = (self.layers(start, false), self.layers(end, false));
        if from.digits == to.digits && from.sign == to.sign && from.affixes == to.affixes {
            return all_of(Source::Shared, self.written(self.layers(start, true))).collect();
        }
        let shares_unit = self.unit.is_some() || from.unit == to.unit;
        let shares_affixes = shares_unit && from.affixes == to.affixes && from.affixes.len() > 1;
        let unit = if shares_unit { self.unit_of_range(&from, &to) } else { Around::default() };
        let end_of = |layers: &Layers| {
            let digits = layers.digits.clone();
            let inside = if shares_affixes { digits } else { self.affixes.wrap(&layers.affixes, digits) };
            if shares_unit { inside } else { layers.unit.wrap(inside) }
        };
        let has_exponent = from.digits.iter().any(|part| part.kind == PartKind::ExponentSeparator);
        // The exponent of each end is written, and so are its sign and its currency when they are not shared.
        let repeats = has_exponent || (!shares_affixes && from.affixes.len() > 0);
        let separator = Part::new(PartKind::Literal, self.separator(repeats));
        let mut ends: Vec<(Source, Part)> = all_of(Source::Start, end_of(&from)).collect();
        ends.push((Source::Shared, separator));
        ends.extend(all_of(Source::End, end_of(&to)));
        let shared = if shares_affixes { from.affixes } else { Around::default() };
        let shared = self.affixes.spaced(&shared, ends.iter().map(|(_, part)| part));
        let before = unit.before.into_iter().chain(shared.before).collect();
        let after = shared.after.into_iter().chain(unit.after).collect();
        merged(all_of(Source::Shared, before).chain(ends).chain(all_of(Source::Shared, after)))
    }

    /// What goes between the ends, with spaces if they repeat something.
    fn separator(&self, repeats: bool) -> String {
        let text = self.range.replace("{0}", "").replace("{1}", "");
        if !repeats {
            return text;
        }
        let space = |has: bool| if has { "" } else { " " };
        let (before, after) = (text.starts_with(char::is_whitespace), text.ends_with(char::is_whitespace));
        format!("{}{text}{}", space(before), space(after))
    }

    fn unit_of_range(&self, from: &Layers, to: &Layers) -> Around {
        let category = self.plurals.of_range(from.category, to.category);
        self.unit.as_ref().map_or_else(Around::default, |unit| unit.around(category))
    }
}

fn all_of(source: Source, parts: Vec<Part>) -> impl Iterator<Item = (Source, Part)> {
    parts.into_iter().map(move |part| (source, part))
}

/// The parts without the empty ones, and with those literals together that follow one another. What two sources have
/// together is of both.
pub(super) fn merged(parts: impl IntoIterator<Item = (Source, Part)>) -> Vec<(Source, Part)> {
    let mut out: Vec<(Source, Part)> = Vec::new();
    for (source, part) in parts {
        match out.last_mut() {
            _ if part.text.is_empty() => {}
            Some((of, last)) if last.kind == PartKind::Literal && part.kind == PartKind::Literal => {
                last.text.push_str(&part.text);
                if *of != source {
                    *of = Source::Shared;
                }
            }
            _ => out.push((source, part)),
        }
    }
    out
}

/// The text of a range.
#[must_use]
pub fn text(parts: &[(Source, Part)]) -> String {
    joined(&parts.iter().map(|(_, part)| part.clone()).collect::<Vec<_>>())
}
