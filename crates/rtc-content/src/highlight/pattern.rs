//! The expressions of the grammars, which are of Oniguruma, as those of `rt-regex` (069 FR-004).

use std::fmt::Write as _;
use std::ops::Range;

use rt_regex::{Flags, Regex};

use super::parts::{Expression, Part, Target, read};

/// The longest expression that the calls of a group may give.
const MAX_LENGTH: usize = 1 << 18;
/// How many times a group may call itself.
const MAX_CALLS: usize = 4;
/// What nothing matches.
const NEVER: &str = "(?!)";

/// What is true where an expression is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Place {
    /// The text has only characters of ASCII.
    pub is_ascii: bool,
    /// The text is the first one of all.
    pub is_first: bool,
    /// The expression starts where the last match ended, and it has to match there.
    pub is_anchor: bool,
}

/// An expression that is ready.
#[derive(Debug)]
pub(super) struct Pattern {
    regex: Regex,
    /// The groups of `regex` that each one of the original is: its own, and those of its calls. The first one is the
    /// whole match.
    groups: Vec<Vec<usize>>,
    is_ascii: bool,
    /// What it finds depends on where the last match ended.
    pub has_anchor: bool,
}

/// The places of the groups of a match; the first one is the whole of it.
pub(super) type Found = Vec<Option<Range<usize>>>;

impl Pattern {
    pub fn new(source: &str, place: Place) -> Result<Self, String> {
        let expression = read(source, place.is_ascii)?;
        let writer = Writer {
            groups: vec![Vec::new(); expression.groups + 1],
            expression: &expression,
            place,
            count: 0,
            calls: Vec::new(),
            is_behind: false,
            has_anchor: false,
            out: String::new(),
        };
        let writer = writer.write(&expression.part)?;
        let flags = Flags { unicode_sets: true, ..Flags::default() };
        let regex = Regex::with_flags(&writer.out, flags).map_err(|error| format!("{error}: {}", writer.out))?;
        Ok(Self { regex, groups: writer.groups, is_ascii: place.is_ascii, has_anchor: writer.has_anchor })
    }

    /// The first match from a place of the text.
    pub fn find(&self, text: &str, from: usize) -> Option<Found> {
        let found = if self.is_ascii {
            self.regex.find_from_ascii(text, from).next()
        } else {
            self.regex.find_from(text, from).next()
        }?;
        // The last one that ended is what a group has; one that has another inside ends in the same place or later.
        let last = |groups: &Vec<usize>| {
            let places = groups.iter().filter_map(|group| found.group(*group));
            places.reduce(|last, place| if place.end > last.end { place } else { last })
        };
        let inside = self.groups.iter().skip(1).map(last);
        Some(std::iter::once(Some(found.range())).chain(inside).collect())
    }
}

struct Writer<'e> {
    expression: &'e Expression,
    place: Place,
    /// The groups of what is written that each one of the original is.
    groups: Vec<Vec<usize>>,
    /// How many groups are written.
    count: usize,
    /// The groups whose calls are being written.
    calls: Vec<usize>,
    /// What is written goes before a place, and is matched from its end.
    is_behind: bool,
    has_anchor: bool,
    out: String,
}

impl Writer<'_> {
    fn write(mut self, part: &Part) -> Result<Self, String> {
        self.part(part)?;
        Ok(self)
    }

    fn part(&mut self, part: &Part) -> Result<(), String> {
        if self.out.len() > MAX_LENGTH {
            return Err("the expression is too long with its calls".to_owned());
        }
        match part {
            Part::Same(text) => self.out.push_str(text),
            Part::Seq(parts) => parts.iter().try_for_each(|part| self.one_of(part))?,
            Part::Any(ways) => {
                for (at, way) in ways.iter().enumerate() {
                    self.out.push_str(if at > 0 { "|" } else { "" });
                    self.part(way)?;
                }
            }
            Part::Group(number, part) => self.group(*number, part)?,
            Part::Atomic(part) => self.atomic(part)?,
            Part::Repeat { part, min, max, is_lazy } => {
                self.wrap("(?:", part)?;
                let max = max.map(|max| max.to_string()).unwrap_or_default();
                let _ = write!(self.out, "{{{min},{max}}}{}", if *is_lazy { "?" } else { "" });
            }
            Part::Look { is_behind, is_not, part } => {
                let sign = if *is_not { '!' } else { '=' };
                let before = std::mem::replace(&mut self.is_behind, *is_behind);
                self.wrap(&format!("(?{}{sign}", if *is_behind { "<" } else { "" }), part)?;
                self.is_behind = before;
            }
            Part::Fold(is_on, part) => self.wrap(if *is_on { "(?i:" } else { "(?-i:" }, part)?,
            Part::Call(target) => self.call(target)?,
            Part::Back(target) => {
                let group = self.number_of(target).and_then(|number| self.groups.get(number)?.last());
                // A group that has matched nothing is not found.
                self.out.push_str(&group.map_or(NEVER.to_owned(), |group| format!("(?:\\{group})")));
            }
            Part::Start => self.out.push_str(if self.place.is_first { r"(?<![\s\S])" } else { NEVER }),
            Part::Anchor => {
                self.has_anchor = true;
                self.out.push_str(if self.place.is_anchor { "" } else { NEVER });
            }
        }
        Ok(())
    }

    /// A part among others, which has its alternatives apart.
    fn one_of(&mut self, part: &Part) -> Result<(), String> {
        if matches!(part, Part::Any(_)) { self.wrap("(?:", part) } else { self.part(part) }
    }

    fn wrap(&mut self, open: &str, part: &Part) -> Result<(), String> {
        self.out.push_str(open);
        self.part(part)?;
        self.out.push(')');
        Ok(())
    }

    fn group(&mut self, number: usize, part: &Part) -> Result<(), String> {
        self.count += 1;
        self.groups[number].push(self.count);
        self.wrap("(", part)
    }

    /// `(?>a)` is `(?=(a))\1`: what a lookahead matched is not tried again.
    fn atomic(&mut self, part: &Part) -> Result<(), String> {
        // Before a place the reference goes first, when the group has nothing.
        if self.is_behind {
            return self.wrap("(?:", part);
        }
        self.count += 1;
        let group = self.count;
        self.wrap("(?=(", part)?;
        let _ = write!(self.out, ")(?:\\{group})");
        Ok(())
    }

    fn number_of(&self, target: &Target) -> Option<usize> {
        match target {
            Target::Number(number) => Some(*number),
            Target::Name(name) => self.expression.names.iter().find(|(known, _)| known == name).map(|(_, at)| *at),
        }
    }

    fn call(&mut self, target: &Target) -> Result<(), String> {
        let number = self.number_of(target).ok_or("a call has no group")?;
        if self.calls.iter().filter(|call| **call == number).count() >= MAX_CALLS {
            self.out.push_str(NEVER);
            return Ok(());
        }
        let part = group_of(&self.expression.part, number).ok_or("a call has no group")?.clone();
        self.calls.push(number);
        self.group(number, &part)?;
        self.calls.pop();
        Ok(())
    }
}

/// What is inside the group with a number.
fn group_of(part: &Part, number: usize) -> Option<&Part> {
    match part {
        Part::Group(known, part) if *known == number => Some(part),
        Part::Seq(parts) | Part::Any(parts) => parts.iter().find_map(|part| group_of(part, number)),
        Part::Group(_, part)
        | Part::Atomic(part)
        | Part::Repeat { part, .. }
        | Part::Look { part, .. }
        | Part::Fold(_, part) => group_of(part, number),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, Pattern, Place};

    type Case = (&'static str, &'static str, &'static str, Option<&'static [Option<(usize, usize)>]>);

    /// What each construct is, its expression, a text, and what `vscode-oniguruma` 2.0.1 finds in it.
    const CASES: &[Case] = &[
        ("possessive repetition", "a++b", "caab", Some(&[Some((1, 4))])),
        ("possessive repetition that gives nothing back", "a++ab", "aaab", None),
        ("atomic group", "(?>a|ab)c", "abc ac", Some(&[Some((4, 6))])),
        ("group inside an atomic one", "(?>(a+))(b)", "aab", Some(&[Some((0, 3)), Some((0, 2)), Some((2, 3))])),
        ("atomic group before a place", "(?<=(?>\\s))x", "x x", Some(&[Some((2, 3))])),
        ("start of a line", "^b", "a b\nb\n", Some(&[Some((4, 5))])),
        ("end of a line", "b$", "ab b\n", Some(&[Some((3, 4))])),
        ("dot without the end of a line", ".+", "\nab\n", Some(&[Some((1, 3))])),
        ("dot with it", "(?m:.+)", "ab\nc\n", Some(&[Some((0, 5))])),
        ("start of the text", "\\A\\w", "ab", Some(&[Some((0, 1))])),
        ("end of the text", "\\w\\z", "ab", Some(&[Some((1, 2))])),
        ("end of the text before the last end of line", "\\w\\Z", "ab\n", Some(&[Some((1, 2))])),
        ("hexadecimal digit", "\\h+", "xyz1fG", Some(&[Some((3, 5))])),
        ("not a hexadecimal digit", "\\H+", "1fxyz", Some(&[Some((2, 5))])),
        ("POSIX set", "[[:alpha:]_]+", "1ab_2", Some(&[Some((1, 4))])),
        ("POSIX set of others", "[[:^digit:]]+", "12ab3", Some(&[Some((2, 4))])),
        ("set inside another", "[a[0-9]]+", "ba12b", Some(&[Some((1, 4))])),
        ("sets that both have it", "[\\w&&[^\\d]]+", "12ab3", Some(&[Some((2, 4))])),
        ("free spaces", "(?x) a  b # words\n c", "abc", Some(&[Some((0, 3))])),
        ("case of a part", "(?i:select)x", "SELECTx", Some(&[Some((0, 7))])),
        ("case from a place on", "a(?i)b", "aB AB", Some(&[Some((0, 2))])),
        ("case of a part put back", "(?i)a(?-i:b)", "AB Ab", Some(&[Some((3, 5))])),
        ("call of a group", "(?<p>\\((?:[^()]|\\g<p>)*\\))", "x(a(b)c)", Some(&[Some((1, 8)), Some((1, 8))])),
        ("call of a group by its number", "(a|b)\\g<1>", "ab", Some(&[Some((0, 2)), Some((1, 2))])),
        ("reference by its name", "(?<q>['\"]).*?\\k<q>", "x\"a'b\"", Some(&[Some((1, 6)), Some((1, 2))])),
        ("condition", "(?<g>a)?(?(<g>)b|c)", "ab", Some(&[Some((0, 2)), Some((0, 1))])),
        ("absent", "/\\*(?~\\*/)\\*/", "/*a*/*/", Some(&[Some((0, 5))])),
        ("code point", "[\\x{e0}-\\x{ff}]+", "aéñz", Some(&[Some((1, 5))])),
        ("property", "\\p{Lu}+", "aÑB", Some(&[Some((1, 4))])),
        ("property of others", "\\p{^L}+", "a12b", Some(&[Some((1, 3))])),
        ("word of any script", "\\w+", "¡año!", Some(&[Some((2, 6))])),
        ("edge of a word", "\\bo\\b", "año o", Some(&[Some((5, 6))])),
        ("braces that are no count", "a{,b}", "a{,b}", Some(&[Some((0, 5))])),
        ("count without a first number", "a{,2}", "aaa", Some(&[Some((0, 2))])),
        ("lazy repetition", "a+?", "aa", Some(&[Some((0, 1))])),
        ("bracket at the start of a set", "[]a]+", "x]a", Some(&[Some((1, 3))])),
        ("comment", "a(?#no)b", "ab", Some(&[Some((0, 2))])),
        ("space of a line", "a\\s+$", "a \n", Some(&[Some((0, 3))])),
        ("end of a line of any kind", "a\\R", "a\n", Some(&[Some((0, 2))])),
        ("negative places", "(?<!a)b(?!c)", "ab bc bd", Some(&[Some((6, 7))])),
    ];

    fn places(found: Found) -> Vec<Option<(usize, usize)>> {
        found.into_iter().map(|place| place.map(|place| (place.start, place.end))).collect()
    }

    #[test]
    fn each_construct_finds_what_oniguruma_does() {
        for &(name, source, text, expected) in CASES {
            // A text of ASCII finds the same with its own expressions as with those of any text.
            for is_ascii in [false, true].into_iter().take(if text.is_ascii() { 2 } else { 1 }) {
                let pattern = Pattern::new(source, Place { is_ascii, is_first: true, is_anchor: false });
                let found = pattern.unwrap_or_else(|error| panic!("{name}: {error}")).find(text, 0).map(places);
                assert_eq!(found.as_deref(), expected, "{name}, ASCII: {is_ascii}");
            }
        }
    }

    #[test]
    fn the_anchor_is_the_end_of_the_last_match() {
        let find = |is_anchor| {
            let place = Place { is_ascii: true, is_first: false, is_anchor };
            Pattern::new(r"\Gb|c", place).expect("an expression").find("abc", 1).map(places)
        };
        assert_eq!(find(true), Some(vec![Some((1, 2))]));
        assert_eq!(find(false), Some(vec![Some((2, 3))]));
    }

    #[test]
    fn an_expression_that_is_wrong_says_so() {
        for source in ["(a", "[a", r"\g<x>", r"\k<x"] {
            assert!(
                Pattern::new(source, Place { is_ascii: true, is_first: true, is_anchor: true }).is_err(),
                "{source}"
            );
        }
    }
}
