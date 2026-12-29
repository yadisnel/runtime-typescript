//! Where a line of text may break: the algorithm of UAX #14 with its default rules.

use crate::layout_tables::{KINDS, KINDS_OF_BLOCKS, KINDS_OF_INDEX};
use crate::properties::place;

const DOTTED_CIRCLE: char = '\u{25CC}';

/// What a line asks of a code point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kind {
    /// `Line_Break`, after rule LB1.
    pub line: Class,
    /// `Bidi_Class`.
    pub bidi: crate::bidi::Class,
    /// Whether `East_Asian_Width` is `F`, `W` or `H`.
    pub is_wide: bool,
    /// Whether it is a pictograph without a character yet.
    pub is_future_emoji: bool,
    /// Which quotation mark it is.
    pub quote: Quote,
}

/// Which quotation mark a code point is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quote {
    /// None that opens or closes only.
    Other,
    /// One of the category `Pi`.
    Opens,
    /// One of the category `Pf`.
    Closes,
}

/// `Line_Break`, by its short names. Rule LB1 leaves no `AI`, `CJ`, `SA`, `SG` nor `XX`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub(crate) enum Class {
    Ak, Al, Ap, As, B2, Ba, Bb, Bk, Cb, Cl, Cm, Cp, Cr, Eb, Em, Ex, Gl, H2, H3, Hh, Hl, Hy, Id, In, Is, Jl, Jt, Jv,
    Lf, Nl, Ns, Nu, Op, Po, Pr, Qu, Ri, Sp, Sy, Vf, Vi, Wj, Zw, Zwj,
}

/// A place where a line may end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineBreak {
    /// How many bytes of the text are before it.
    pub at: usize,
    /// Whether the line has to end here: after a line break and at the end of the text.
    pub is_required: bool,
}

pub(crate) fn kind(c: char) -> Kind {
    KINDS[usize::from(KINDS_OF_BLOCKS[place(&KINDS_OF_INDEX, u32::from(c))])]
}

/// A character with the marks after it, which go where it goes (LB9).
#[derive(Clone, Copy, Debug)]
struct Unit {
    at: usize,
    class: Class,
    kind: Kind,
    is_circle: bool,
    /// Whether its last character is a ZWJ (`LB8a`).
    joins: bool,
    /// Whether it is the first of the two regional indicators of a flag.
    starts_a_flag: bool,
}

impl Unit {
    fn is(&self, classes: &[Class]) -> bool {
        classes.contains(&self.class)
    }

    /// `AK`, `AS` or the dotted circle, which starts a syllable of the Brahmic scripts (`LB28a`).
    fn is_syllable(&self) -> bool {
        self.is_circle || self.is(&[Class::Ak, Class::As])
    }
}

fn units(text: &str) -> Vec<Unit> {
    use Class::{Al, Bk, Cm, Cr, Lf, Nl, Ri, Sp, Zw, Zwj};
    let mut units: Vec<Unit> = Vec::new();
    for (at, c) in text.char_indices() {
        let kind = kind(c);
        let is_mark = matches!(kind.line, Cm | Zwj);
        if let Some(last) = units.last_mut().filter(|last| is_mark && !last.is(&[Bk, Cr, Lf, Nl, Sp, Zw])) {
            last.joins = kind.line == Zwj;
            continue;
        }
        // A mark without a letter is one (LB10).
        let class = if is_mark { Al } else { kind.line };
        let starts_a_flag = class == Ri && !units.last().is_some_and(|last| last.starts_a_flag);
        let (is_circle, joins) = (c == DOTTED_CIRCLE, kind.line == Zwj);
        units.push(Unit { at, class, kind, is_circle, joins, starts_a_flag });
    }
    units
}

/// The places where a line of `text` may end, with the end of the text as the last one.
///
/// ```
/// let places: Vec<usize> = rt_cldr::line_breaks("a well-known word").iter().map(|place| place.at).collect();
/// assert_eq!(places, [2, 7, 13, 17]);
/// ```
#[must_use]
pub fn line_breaks(text: &str) -> Vec<LineBreak> {
    let units = units(text);
    let mut breaks = Vec::new();
    for n in 1..units.len() {
        let place = Place { units: &units, n };
        let is_required = place.ends_a_line();
        if is_required || place.may_break() {
            breaks.push(LineBreak { at: units[n].at, is_required });
        }
    }
    if !units.is_empty() {
        breaks.push(LineBreak { at: text.len(), is_required: true });
    }
    breaks
}

/// Between a unit and the one before.
struct Place<'a> {
    units: &'a [Unit],
    n: usize,
}

impl Place<'_> {
    fn before(&self) -> &Unit {
        &self.units[self.n - 1]
    }

    fn after(&self) -> &Unit {
        &self.units[self.n]
    }

    fn next(&self) -> Option<&Unit> {
        self.units.get(self.n + 1)
    }

    /// The units before this place without the spaces at their end.
    fn without_spaces(&self) -> &[Unit] {
        let end = self.units[..self.n].iter().rposition(|unit| unit.class != Class::Sp);
        &self.units[..end.map_or(0, |end| end + 1)]
    }

    /// LB4 and LB5.
    fn ends_a_line(&self) -> bool {
        use Class::{Bk, Cr, Lf, Nl};
        match self.before().class {
            Bk | Lf | Nl => true,
            Cr => self.after().class != Lf,
            _ => false,
        }
    }

    fn may_break(&self) -> bool {
        let rules = [Self::controls, Self::spaces, Self::quotes_and_hyphens, Self::numbers, Self::words];
        rules.iter().find_map(|rule| rule(self)).unwrap_or(true)
    }

    /// LB6 to `LB12a`.
    fn controls(&self) -> Option<bool> {
        use Class::{Ba, Bk, Cr, Gl, Hh, Hy, Lf, Nl, Sp, Wj, Zw};
        let (before, after) = (self.before(), self.after());
        if after.is(&[Bk, Cr, Lf, Nl, Sp, Zw]) {
            return Some(false);
        }
        if self.without_spaces().last().is_some_and(|unit| unit.class == Zw) {
            return Some(true);
        }
        let is_glued = before.joins || after.class == Wj || before.is(&[Wj, Gl]);
        (is_glued || after.class == Gl && !before.is(&[Sp, Ba, Hy, Hh])).then_some(false)
    }

    /// LB13 to LB18.
    fn spaces(&self) -> Option<bool> {
        use Class::{B2, Cl, Cp, Ex, Is, Ns, Nu, Op, Sp, Sy};
        let (before, after) = (self.before(), self.after());
        let text = self.without_spaces();
        let last = text.last().map(|unit| unit.class);
        if after.is(&[Cl, Cp, Ex, Sy]) || last == Some(Op) || opens_a_quote(text) || self.closes_a_quote() {
            return Some(false);
        }
        if before.class == Sp && after.class == Is && self.next().is_some_and(|next| next.class == Nu) {
            return Some(true);
        }
        let is_kept = match after.class {
            Is => true,
            Ns => matches!(last, Some(Cl | Cp)),
            B2 => last == Some(B2),
            _ => false,
        };
        if is_kept { Some(false) } else { (before.class == Sp).then_some(true) }
    }

    /// `LB15b`.
    fn closes_a_quote(&self) -> bool {
        use Class::{Bk, Cl, Cp, Cr, Ex, Gl, Is, Lf, Nl, Qu, Sp, Sy, Wj, Zw};
        let after = self.after();
        let ends = |next: &Unit| next.is(&[Sp, Gl, Wj, Cl, Qu, Cp, Ex, Is, Sy, Bk, Cr, Lf, Nl, Zw]);
        after.class == Qu && after.kind.quote == Quote::Closes && self.next().is_none_or(ends)
    }

    /// LB19 to LB22.
    fn quotes_and_hyphens(&self) -> Option<bool> {
        use Class::{Al, Ba, Bb, Cb, Hh, Hl, Hy, In, Ns, Sy};
        let (before, after) = (self.before(), self.after());
        if self.is_beside_a_quote() {
            return Some(false);
        }
        if before.class == Cb || after.class == Cb {
            return Some(true);
        }
        let earlier = self.n.checked_sub(2).map(|n| &self.units[n]);
        let is_hyphen = before.is(&[Hy, Hh]);
        let is_kept = is_hyphen && after.is(&[Al, Hl]) && earlier.is_none_or(starts_a_word)
            || after.is(&[Ba, Hh, Hy, Ns, In])
            || before.class == Bb
            || is_hyphen && after.class != Hl && earlier.is_some_and(|unit| unit.class == Hl)
            || before.class == Sy && after.class == Hl;
        is_kept.then_some(false)
    }

    /// LB19 and `LB19a`.
    fn is_beside_a_quote(&self) -> bool {
        let (before, after) = (self.before(), self.after());
        let is_narrow = |unit: Option<&Unit>| unit.is_none_or(|unit| !unit.kind.is_wide);
        let earlier = self.n.checked_sub(2).map(|n| &self.units[n]);
        after.class == Class::Qu && (after.kind.quote != Quote::Opens || !before.kind.is_wide || is_narrow(self.next()))
            || before.class == Class::Qu
                && (before.kind.quote != Quote::Closes || !after.kind.is_wide || is_narrow(earlier))
    }

    /// LB23 to LB25.
    fn numbers(&self) -> Option<bool> {
        use Class::{Al, Cl, Cp, Eb, Em, Hl, Hy, Id, Is, Nu, Op, Po, Pr, Sy};
        let (before, after) = (self.before().class, self.after().class);
        let is_kept = match (before, after) {
            (Al | Hl, Nu | Po | Pr)
            | (Nu | Po | Pr, Al | Hl)
            | (Hy | Is | Nu | Po | Pr, Nu)
            | (Pr, Id | Eb | Em)
            | (Id | Eb | Em, Po) => true,
            (Cl | Cp, Po | Pr) => ends_a_number(&self.units[..self.n - 1]),
            (Nu | Sy | Is, Po | Pr) | (Sy, Nu) => ends_a_number(&self.units[..self.n]),
            (Po | Pr, Op) => {
                let rest: Vec<Class> = self.units[self.n + 1..].iter().take(2).map(|unit| unit.class).collect();
                matches!(rest[..], [Nu, ..] | [Is, Nu])
            }
            _ => false,
        };
        is_kept.then_some(false)
    }

    /// LB26 to `LB30b`.
    fn words(&self) -> Option<bool> {
        use Class::{Al, Cp, Eb, Em, H2, H3, Hl, Is, Jl, Jt, Jv, Nu, Op, Po, Pr, Ri};
        let (before, after) = (self.before(), self.after());
        let is_kept = match (before.class, after.class) {
            (Jl, Jl | Jv | H2 | H3)
            | (Jv | H2, Jv | Jt)
            | (Jt | H3, Jt)
            | (Jl | Jv | Jt | H2 | H3, Po)
            | (Pr, Jl | Jv | Jt | H2 | H3)
            | (Al | Hl | Is, Al | Hl)
            | (Eb, Em) => true,
            (Al | Hl | Nu, Op) => !after.kind.is_wide,
            (Cp, Al | Hl | Nu) => !before.kind.is_wide,
            (Ri, Ri) => before.starts_a_flag,
            (_, Em) => before.kind.is_future_emoji,
            _ => false,
        };
        (is_kept || self.is_in_a_syllable()).then_some(false)
    }

    /// `LB28a`.
    fn is_in_a_syllable(&self) -> bool {
        use Class::{Ak, Ap, Vf, Vi};
        let (before, after) = (self.before(), self.after());
        let earlier = self.n.checked_sub(2).map(|n| &self.units[n]);
        before.class == Ap && after.is_syllable()
            || before.is_syllable() && after.is(&[Vf, Vi])
            || before.class == Vi && earlier.is_some_and(Unit::is_syllable) && (after.class == Ak || after.is_circle)
            || before.is_syllable() && after.is_syllable() && self.next().is_some_and(|next| next.class == Vf)
    }
}

/// Whether `text` ends with a mark that opens a quotation (`LB15a`).
fn opens_a_quote(text: &[Unit]) -> bool {
    use Class::{Bk, Cr, Gl, Lf, Nl, Op, Qu, Sp, Zw};
    let [before @ .., quote] = text else { return false };
    quote.class == Qu
        && quote.kind.quote == Quote::Opens
        && before.last().is_none_or(|unit| unit.is(&[Bk, Cr, Lf, Nl, Op, Qu, Gl, Sp, Zw]))
}

/// Whether a hyphen after `unit` is the first character of a word (`LB20a`).
fn starts_a_word(unit: &Unit) -> bool {
    use Class::{Bk, Cb, Cr, Gl, Lf, Nl, Sp, Zw};
    unit.is(&[Bk, Cr, Lf, Nl, Sp, Zw, Cb, Gl])
}

/// Whether `text` ends with a digit and any `SY` and `IS` after it.
fn ends_a_number(text: &[Unit]) -> bool {
    let last = text.iter().rfind(|unit| !unit.is(&[Class::Sy, Class::Is]));
    last.is_some_and(|unit| unit.class == Class::Nu)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<&str> {
        let places: Vec<usize> = line_breaks(text).iter().map(|place| place.at).collect();
        let starts = [0].into_iter().chain(places.iter().copied());
        starts.zip(&places).map(|(start, end)| &text[start..*end]).collect()
    }

    #[test]
    fn words_break_after_their_spaces() {
        assert_eq!(lines("Hello  big world"), ["Hello  ", "big ", "world"]);
        assert_eq!(lines("¿Qué? «No» (12,5 %)."), ["¿Qué? ", "«No» ", "(12,5 ", "%)."]);
        assert_eq!(lines("日本語です。"), ["日", "本", "語", "で", "す。"]);
        assert!(line_breaks("").is_empty());
    }

    #[test]
    fn a_line_break_ends_the_line() {
        let places = line_breaks("a\r\nb c\n");
        let required: Vec<(usize, bool)> = places.iter().map(|place| (place.at, place.is_required)).collect();
        assert_eq!(required, [(3, true), (5, false), (7, true)]);
    }
}
