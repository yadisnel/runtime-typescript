//! The regular expressions of `rt:text` (025 FR-003): the automaton of a pattern finds its matches, and the engine of
//! `RegExp` reads their groups. That engine does everything for a pattern without an automaton.
//!
//! ```
//! use rt_std_text::regex::Regex;
//!
//! let regex = Regex::new(br"(\d+)-(x)?", b"").unwrap();
//! assert_eq!(regex.matches(b"a 12-", 0, 1, true).unwrap(), [vec![Some(2..5), Some(2..4), None]]);
//! assert_eq!(regex.replace(b"12-x 3-", b"<$1>", 0, usize::MAX).unwrap(), b"<12> <3>");
//! ```

use std::borrow::Cow;
use std::cell::OnceCell;
use std::ops::Range;

pub use rt_std_lang::regexp::{Failure, Invalid};
use rt_std_lang::regexp::{Pattern, Text};

use crate::dfa::{self, Dfa};

/// The places of a match in UTF-16 units: those of the whole and, when they are asked for, those of each group.
pub type Found = Vec<Option<Range<usize>>>;

/// A compiled pattern.
#[derive(Debug)]
pub struct Regex {
    source: Box<[u8]>,
    flags: Box<[u8]>,
    /// The tables of its automaton, when it has one.
    tables: Option<Cow<'static, [u8]>>,
    /// The other engine, which a pattern with an automaton needs only for its groups.
    pattern: OnceCell<Pattern>,
}

/// The flags of a regular expression.
const FLAGS: &str = "dgimsuvy";

/// The pattern and the flags of a template of `re`: the flags follow its last `/`, and any other `/` is of the pattern.
#[must_use]
pub fn split_template(template: &str) -> (&str, &str) {
    let parts = template.rsplit_once('/');
    parts.filter(|(_, flags)| flags.chars().all(|flag| FLAGS.contains(flag))).unwrap_or((template, ""))
}

impl Regex {
    /// The pattern `source` with these flags.
    ///
    /// # Errors
    ///
    /// [`Invalid`] when `flags` or `source` is not valid.
    pub fn new(source: &[u8], flags: &[u8]) -> Result<Self, Invalid> {
        let tables = dfa::compile(source, flags)?.map(Cow::Owned);
        let regex = Self { source: source.into(), flags: flags.into(), tables, pattern: OnceCell::new() };
        if regex.tables.is_none() {
            regex.pattern()?;
        }
        Ok(regex)
    }

    /// The same with the tables that [`dfa::compile`] gave for it when the program was built; none when they are not
    /// those of an automaton.
    #[must_use]
    pub fn with_tables(source: &[u8], flags: &[u8], tables: &'static [u8]) -> Option<Self> {
        Dfa::new(tables)?;
        let tables = Some(Cow::Borrowed(tables));
        Some(Self { source: source.into(), flags: flags.into(), tables, pattern: OnceCell::new() })
    }

    fn pattern(&self) -> Result<&Pattern, Invalid> {
        if let Some(pattern) = self.pattern.get() {
            return Ok(pattern);
        }
        let pattern = Pattern::new(&self.source, &self.flags)?;
        Ok(self.pattern.get_or_init(|| pattern))
    }

    /// The other engine. Both read a pattern with the same parser, so one with an automaton is valid here too.
    fn engine(&self) -> &Pattern {
        self.pattern().expect("a pattern that was read before")
    }

    fn dfa(&self) -> Option<Dfa<'_>> {
        self.tables.as_deref().and_then(Dfa::new)
    }

    /// The name of each group in order; empty for one without a name.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let pattern = self.engine();
        let mut names = vec![String::new(); pattern.group_count()];
        for (name, groups) in pattern.names() {
            for group in groups {
                names[group - 1] = name.to_string();
            }
        }
        names
    }

    /// Whether the pattern matches somewhere in `text`.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn test(&self, text: &[u8]) -> Result<bool, Failure> {
        match self.dfa() {
            Some(dfa) => Ok(dfa.test(text, dfa::Place::START)),
            None => Ok(self.engine().exec(&Text::new(text), 0)?.is_some()),
        }
    }

    /// The first `most` matches of `text` from the unit `from` on, with the groups of each one when `with_groups`.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn matches(&self, text: &[u8], from: usize, most: usize, with_groups: bool) -> Result<Vec<Found>, Failure> {
        let Some(dfa) = self.dfa() else { return self.searched(&Text::new(text), from, most, with_groups) };
        let Some(from) = dfa.place(text, from) else { return Ok(Vec::new()) };
        let places = dfa.matches(text, from).take(most).map(|found| found.start.unit()..found.end.unit());
        if !with_groups || self.engine().group_count() == 0 {
            return Ok(places.map(|place| vec![Some(place)]).collect());
        }
        let read = Text::new(text);
        let with_its_groups = |place: Range<usize>| {
            let found = self.engine().match_at(&read, place.start)?;
            let groups = found.map_or_else(|| vec![None; self.engine().group_count()], |found| found.captures);
            Ok([vec![Some(place)], groups].concat())
        };
        places.map(with_its_groups).collect()
    }

    /// The same with the other engine alone.
    fn searched(&self, text: &Text<'_>, from: usize, most: usize, with_groups: bool) -> Result<Vec<Found>, Failure> {
        let pattern = self.engine();
        let (mut all, mut at) = (Vec::new(), from);
        while all.len() < most
            && let Some(found) = pattern.exec(text, at)?
        {
            at = if found.range.is_empty() { pattern.after(text, found.range.end) } else { found.range.end };
            let groups = if with_groups { found.captures } else { Vec::new() };
            all.push([vec![Some(found.range)], groups].concat());
        }
        Ok(all)
    }

    /// `text` with `replacement` in place of its first `most` matches from the unit `from` on. `$1`, `$<name>`, `$&` and the rest are those of
    /// `String.prototype.replace`.
    ///
    /// # Errors
    ///
    /// [`Failure`].
    pub fn replace(&self, text: &[u8], replacement: &[u8], from: usize, most: usize) -> Result<Vec<u8>, Failure> {
        let found = self.matches(text, from, most, replacement.contains(&b'$'))?;
        self.engine().replace_found(&Text::new(text), &found, replacement)
    }

    /// The first `limit` pieces of `text` between the matches, with the groups of each match after the piece before it,
    /// as `String.prototype.split` gives them.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn split(&self, text: &[u8], limit: usize) -> Result<Found, Failure> {
        let length = Text::new(text).len();
        let found = self.matches(text, 0, usize::MAX, true)?;
        if limit == 0 || length == 0 && !found.is_empty() {
            return Ok(Vec::new());
        }
        let (mut pieces, mut done) = (Vec::new(), 0);
        for groups in found {
            let Some(whole) = groups[0].clone().filter(|whole| whole.start < length) else { break };
            // An empty match where the last one ended separates nothing.
            if whole.end == done {
                continue;
            }
            pieces.push(Some(done..whole.start));
            pieces.extend(groups.into_iter().skip(1));
            done = whole.end;
        }
        pieces.push(Some(done..length));
        Ok(pieces.into_iter().take(limit).collect())
    }
}
