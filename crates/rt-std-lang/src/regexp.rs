//! `RegExp` and the members of `String` that take one, over the engine `rt-regex`. A text is WTF-8, as the
//! strings, and each place in it is a count of UTF-16 units, as in JavaScript.
//!
//! ```
//! use rt_std_lang::regexp::{Pattern, Text};
//!
//! let date = Pattern::new(br"(?<year>\d{4})-(\d\d)", b"g").unwrap();
//! let text = Text::new(b"from 2026-11 to 2026-12");
//! let matches = date.matches(&text, 0).unwrap();
//! assert_eq!(matches[1].range, 16..23);
//! let replaced = date.replace(&text, &matches, b"$2/$<year>").unwrap();
//! assert_eq!(replaced, b"from 11/2026 to 12/2026");
//! ```

use std::fmt::{self, Write as _};
use std::ops::{BitOr, Range};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use rt_regex::{Assertion, Match, Shape};
use rt_regex::{BudgetedMatch, Regex};

use crate::wtf8::{code_points, from_units, units};

/// The steps every search has when the project sets nothing.
const DEFAULT_STEPS: u64 = 1_000_000;
/// Those that a search has besides for each unit of the text it may read.
const STEPS_PER_UNIT: u64 = 16;
/// The searches of an operation, as the replacement of every match, have together the steps of so many of them: each
/// one may read all the text that is left.
const SEARCHES: u64 = 8;
/// The characters that an automaton reads in a step.
const READ_PER_STEP: usize = 8;

static MAX_STEPS: AtomicU64 = AtomicU64::new(DEFAULT_STEPS);

/// Gives every search of the program `steps` steps, which `limits.regex_max_steps` of the project says.
pub fn limit_steps(steps: u64) {
    MAX_STEPS.store(steps, Ordering::Relaxed);
}

/// The steps of a search in a text of `length` units.
fn steps_of(length: usize) -> u64 {
    MAX_STEPS.load(Ordering::Relaxed).saturating_add(STEPS_PER_UNIT.saturating_mul(length as u64))
}

/// The steps that the searches of an operation have left.
#[derive(Debug)]
pub struct Steps(u64);

impl Steps {
    /// Those of an operation on a text of `length` units.
    #[must_use]
    pub fn of(length: usize) -> Self {
        Self(steps_of(length).saturating_mul(SEARCHES))
    }

    /// Takes those of a search with an automaton, which read `length` characters.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`] when there are not so many.
    pub fn read(&mut self, length: usize) -> Result<(), Failure> {
        self.0 = self.0.checked_sub(1 + (length / READ_PER_STEP) as u64).ok_or(Failure::Steps)?;
        Ok(())
    }
}

/// The longest string.
const MAX_LENGTH: usize = u32::MAX as usize;

/// The flags of a regular expression.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(u8);

impl Flags {
    /// `d`: a match says the places of its groups.
    pub const HAS_INDICES: Self = Self(1);
    /// `g`: every match.
    pub const GLOBAL: Self = Self(1 << 1);
    /// `i`: without the difference of case.
    pub const IGNORE_CASE: Self = Self(1 << 2);
    /// `m`: `^` and `$` are those of a line.
    pub const MULTILINE: Self = Self(1 << 3);
    /// `s`: `.` is also the end of a line.
    pub const DOT_ALL: Self = Self(1 << 4);
    /// `u`: by code points.
    pub const UNICODE: Self = Self(1 << 5);
    /// `v`: by code points, with the operations of sets.
    pub const UNICODE_SETS: Self = Self(1 << 6);
    /// `y`: only the match that begins at `lastIndex`.
    pub const STICKY: Self = Self(1 << 7);

    /// The letter of each flag, in the order of `flags`.
    const LETTERS: [(u8, Self); 8] = [
        (b'd', Self::HAS_INDICES),
        (b'g', Self::GLOBAL),
        (b'i', Self::IGNORE_CASE),
        (b'm', Self::MULTILINE),
        (b's', Self::DOT_ALL),
        (b'u', Self::UNICODE),
        (b'v', Self::UNICODE_SETS),
        (b'y', Self::STICKY),
    ];

    /// The flags of the text `letters`; none when a letter is no flag or is there twice, or when it has `u` and `v`.
    #[must_use]
    pub fn parse(letters: &[u8]) -> Option<Self> {
        let flags = letters.iter().try_fold(Self::default(), |flags, letter| {
            let (_, flag) = Self::LETTERS.iter().find(|(known, _)| known == letter)?;
            (!flags.has(*flag)).then_some(flags | *flag)
        })?;
        (!(flags.has(Self::UNICODE) && flags.has(Self::UNICODE_SETS))).then_some(flags)
    }

    /// Whether `flag` is one of them.
    #[must_use]
    pub const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }

    /// Whether the text is read by code points.
    #[must_use]
    pub const fn by_code_points(self) -> bool {
        self.has(Self::UNICODE) || self.has(Self::UNICODE_SETS)
    }

    fn of_engine(self) -> rt_regex::Flags {
        rt_regex::Flags {
            icase: self.has(Self::IGNORE_CASE),
            multiline: self.has(Self::MULTILINE),
            dot_all: self.has(Self::DOT_ALL),
            no_opt: false,
            unicode: self.has(Self::UNICODE),
            unicode_sets: self.has(Self::UNICODE_SETS),
        }
    }
}

impl BitOr for Flags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// The value of `flags`.
impl fmt::Display for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut letters = Self::LETTERS.iter().filter(|(_, flag)| self.has(*flag));
        letters.try_for_each(|(letter, _)| f.write_char(char::from(*letter)))
    }
}

/// Why a pattern is no regular expression: the message of its `SyntaxError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Invalid {}

/// Why a member gives nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// A search took more steps than it has: `ERR_REGEX_STEPS`.
    Steps,
    /// The string would be longer than a string can be: `ERR_STRING_TOO_LONG`.
    TooLong,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Steps => "The regular expression exceeded its step limit",
            Self::TooLong => "The string is too long",
        })
    }
}

impl std::error::Error for Failure {}

/// A text as the engine reads it, which several searches share.
#[derive(Debug)]
pub struct Text<'t>(Form<'t>);

#[derive(Debug)]
enum Form<'t> {
    Ascii(&'t str),
    Units(Rc<[u16]>),
}

impl<'t> Text<'t> {
    /// The text of these bytes of WTF-8.
    #[must_use]
    pub fn new(text: &'t [u8]) -> Self {
        let ascii = std::str::from_utf8(text).ok().filter(|text| text.is_ascii());
        Self(ascii.map_or_else(|| Form::Units(units(text).collect()), Form::Ascii))
    }

    /// The text of `text`, which has no characters but those of ASCII.
    #[must_use]
    pub const fn ascii(text: &'t str) -> Self {
        Self(Form::Ascii(text))
    }

    /// The text of these UTF-16 units.
    #[must_use]
    pub const fn of_units(units: Rc<[u16]>) -> Self {
        Self(Form::Units(units))
    }

    /// Its UTF-16 units.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Form::Ascii(text) => text.len(),
            Form::Units(units) => units.len(),
        }
    }

    /// Whether it is `""`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether a surrogate pair begins at `at`.
    fn has_pair_at(&self, at: usize) -> bool {
        let Form::Units(units) = &self.0 else { return false };
        matches!(units.get(at..at + 2), Some([0xD800..0xDC00, 0xDC00..0xE000]))
    }
}

/// The characters of a source: units, or code points with the flags `u` and `v`.
type Characters = std::vec::IntoIter<u32>;

/// What `parse` reads in `source` with these flags.
fn read<T>(
    source: &[u8],
    flags: &[u8],
    parse: impl FnOnce(Characters, rt_regex::Flags) -> Result<T, rt_regex::Error>,
) -> Result<(Flags, T), Invalid> {
    let Some(parsed) = Flags::parse(flags) else {
        let flags = String::from_utf8_lossy(flags);
        return Err(Invalid(format!("Invalid flags supplied to RegExp constructor '{flags}'")));
    };
    let characters: Vec<u32> =
        if parsed.by_code_points() { code_points(source).collect() } else { units(source).map(u32::from).collect() };
    let read = parse(characters.into_iter(), parsed.of_engine()).map_err(|error| {
        let source = String::from_utf8_lossy(source);
        Invalid(format!("Invalid regular expression: /{source}/{parsed}: {error}"))
    })?;
    Ok((parsed, read))
}

/// The flags and the tree of `new RegExp(source, flags)`, for an automaton; no tree when the pattern has a lookaround
/// or a reference to a group.
///
/// # Errors
///
/// [`Invalid`] when `flags` or `source` is not valid.
pub fn shape(source: &[u8], flags: &[u8]) -> Result<(Flags, Option<Shape>), Invalid> {
    read(source, flags, rt_regex::shape)
}

/// A regular expression.
#[derive(Debug)]
pub struct Pattern {
    regex: Regex,
    flags: Flags,
    names: Vec<(Box<str>, Vec<usize>)>,
}

impl Pattern {
    /// `new RegExp(source, flags)`.
    ///
    /// # Errors
    ///
    /// [`Invalid`] when `flags` or `source` is not valid.
    pub fn new(source: &[u8], flags: &[u8]) -> Result<Self, Invalid> {
        let (parsed, regex) = read(source, flags, Regex::from_unicode)?;
        Ok(Self { names: names_of(&regex), regex, flags: parsed })
    }

    /// Its flags.
    #[must_use]
    pub const fn flags(&self) -> Flags {
        self.flags
    }

    /// How many groups it has, without the whole match.
    #[must_use]
    pub fn group_count(&self) -> usize {
        self.regex.group_count()
    }

    /// The names of its groups in their order, each with the numbers of the groups that have it: several when they are
    /// in different alternatives.
    #[must_use]
    pub fn names(&self) -> &[(Box<str>, Vec<usize>)] {
        &self.names
    }

    /// The match of `exec` with `at` as its `lastIndex`: the first one from there, or with the flag `y` the one that
    /// begins there.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn exec(&self, text: &Text<'_>, at: usize) -> Result<Option<Match>, Failure> {
        self.exec_with(text, at, &mut Steps::of(text.len()))
    }

    /// The same for a search of an operation, which leaves in `steps` those of the next ones.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn exec_with(&self, text: &Text<'_>, at: usize, steps: &mut Steps) -> Result<Option<Match>, Failure> {
        self.search(text, at, self.flags.has(Flags::STICKY), steps)
    }

    /// The match that begins at `at`, for a search of an operation.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn match_at(&self, text: &Text<'_>, at: usize, steps: &mut Steps) -> Result<Option<Match>, Failure> {
        self.search(text, at, true, steps)
    }

    fn search(&self, text: &Text<'_>, at: usize, only_there: bool, all: &mut Steps) -> Result<Option<Match>, Failure> {
        let Some(left) = text.len().checked_sub(at) else { return Ok(None) };
        let most = steps_of(left).min(all.0);
        let (mut own, regex) = (most, &self.regex);
        let steps = &mut own;
        let found = match (&text.0, self.flags.by_code_points(), only_there) {
            (Form::Ascii(text), _, false) => regex.find_from_budgeted(text, at, steps),
            (Form::Ascii(text), _, true) => regex.match_at_budgeted(text, at, steps),
            (Form::Units(units), false, false) => regex.find_from_ucs2_budgeted(units, at, steps),
            (Form::Units(units), false, true) => regex.match_at_ucs2_budgeted(units, at, steps),
            (Form::Units(units), true, false) => regex.find_from_utf16_budgeted(units, at, steps),
            (Form::Units(units), true, true) => regex.match_at_utf16_budgeted(units, at, steps),
        };
        all.0 -= most - own;
        match found {
            BudgetedMatch::Match(found) => Ok(Some(found)),
            BudgetedMatch::NoMatch => Ok(None),
            BudgetedMatch::BudgetExhausted => Err(Failure::Steps),
        }
    }

    /// The matches from `at`: every one with the flag `g`, and at most one without it.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn matches(&self, text: &Text<'_>, at: usize) -> Result<Vec<Match>, Failure> {
        let mut matches = Vec::new();
        let (mut at, mut steps) = (at, Steps::of(text.len()));
        while let Some(found) = self.exec_with(text, at, &mut steps)? {
            at = if found.range.is_empty() { self.after(text, found.range.end) } else { found.range.end };
            matches.push(found);
            if !self.flags.has(Flags::GLOBAL) {
                break;
            }
        }
        Ok(matches)
    }

    /// The place after the character at `at`.
    #[must_use]
    pub fn after(&self, text: &Text<'_>, at: usize) -> usize {
        if self.flags.by_code_points() && text.has_pair_at(at) { at + 2 } else { at + 1 }
    }

    /// `text` with `replacement` in place of each of its `matches`, which [`Pattern::matches`] gave.
    ///
    /// # Errors
    ///
    /// [`Failure::TooLong`].
    pub fn replace(&self, text: &Text<'_>, matches: &[Match], replacement: &[u8]) -> Result<Vec<u8>, Failure> {
        let places = |found: &Match| (0..=found.captures.len()).map(|group| found.group(group)).collect();
        self.replace_found(text, &matches.iter().map(places).collect::<Vec<_>>(), replacement)
    }

    /// The same for matches of another engine: the place of each whole match, and after it those of its groups when
    /// `replacement` has a `$`.
    ///
    /// # Errors
    ///
    /// [`Failure::TooLong`].
    pub fn replace_found(
        &self,
        text: &Text<'_>,
        matches: &[Vec<Option<Range<usize>>>],
        replacement: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let parts = self.parts(replacement);
        let mut pieces = Vec::new();
        let mut done = 0;
        for found in matches {
            let Some(whole) = found.first().cloned().flatten() else { continue };
            pieces.push(Piece::Cut(done..whole.start));
            done = whole.end;
            pieces.extend(parts.iter().filter_map(|part| match part {
                Part::Text(text) => Some(Piece::Text(text)),
                Part::Groups(groups) => {
                    groups.iter().find_map(|group| found.get(*group).cloned().flatten()).map(Piece::Cut)
                }
                Part::Before => Some(Piece::Cut(0..whole.start)),
                Part::After => Some(Piece::Cut(done..text.len())),
            }));
        }
        pieces.push(Piece::Cut(done..text.len()));
        joined(text, &pieces, std::str::from_utf8(replacement).is_ok())
    }

    /// The parts of a replacement (`GetSubstitution` of ECMA-262).
    fn parts<'r>(&'r self, replacement: &'r [u8]) -> Vec<Part<'r>> {
        let mut parts = Vec::new();
        let (mut from, mut at) = (0, 0);
        // Without it, each `$<` of a text that never closes a name would look for the end in all the rest.
        let last_close = replacement.iter().rposition(|byte| *byte == b'>');
        while let Some(found) = replacement[at..].iter().position(|byte| *byte == b'$') {
            at += found;
            if let Some((part, length)) = self.part(&replacement[at + 1..], last_close > Some(at)) {
                parts.extend([Part::Text(&replacement[from..at]), part]);
                at += length;
                from = at + 1;
            }
            at += 1;
        }
        parts.push(Part::Text(&replacement[from..]));
        parts
    }

    /// The part that `after`, what follows a `$`, begins with, and its bytes; none when the `$` is text. `has_close` is
    /// whether `after` has a `>`.
    fn part(&self, after: &[u8], has_close: bool) -> Option<(Part<'static>, usize)> {
        let part = match after.first()? {
            b'$' => Part::Text(b"$"),
            b'&' => Part::Groups(vec![0]),
            b'`' => Part::Before,
            b'\'' => Part::After,
            b'<' if has_close && !self.names.is_empty() => {
                let end = after.iter().position(|byte| *byte == b'>')?;
                let named = self.names.iter().find(|(name, _)| name.as_bytes() == &after[1..end]);
                return Some((Part::Groups(named.map_or_else(Vec::new, |(_, groups)| groups.clone())), end + 1));
            }
            _ => return self.numbered(after),
        };
        Some((part, 1))
    }

    /// The group whose number `after` begins with: of two digits when there is such a group, or else of one.
    fn numbered(&self, after: &[u8]) -> Option<(Part<'static>, usize)> {
        let digits = after.iter().take(2).take_while(|byte| byte.is_ascii_digit()).count();
        (1..=digits).rev().find_map(|length| {
            let number = after[..length].iter().fold(0, |number, digit| number * 10 + usize::from(digit - b'0'));
            (1..=self.group_count()).contains(&number).then(|| (Part::Groups(vec![number]), length))
        })
    }

    /// The pieces of `text.split(pattern, limit)`; none for a group that took no part.
    ///
    /// # Errors
    ///
    /// [`Failure::Steps`].
    pub fn split(&self, text: &Text<'_>, limit: usize) -> Result<Vec<Option<Range<usize>>>, Failure> {
        let mut steps = Steps::of(text.len());
        if limit == 0 || text.is_empty() && self.search(text, 0, true, &mut steps)?.is_some() {
            return Ok(Vec::new());
        }
        let mut pieces = Vec::new();
        let (mut done, mut at) = (0, 0);
        while pieces.len() < limit && at < text.len() {
            let Some(found) = self.search(text, at, false, &mut steps)? else { break };
            let Range { start, end } = found.range;
            if start == text.len() {
                break;
            }
            if end == done {
                at = self.after(text, start);
                continue;
            }
            pieces.push(Some(done..start));
            pieces.extend(found.captures);
            (done, at) = (end, end);
        }
        pieces.push(Some(done..text.len()));
        Ok(pieces.into_iter().take(limit).collect())
    }
}

fn names_of(regex: &Regex) -> Vec<(Box<str>, Vec<usize>)> {
    let mut names: Vec<(Box<str>, Vec<usize>)> = Vec::new();
    for (name, group) in regex.group_names().iter().zip(1..).filter(|(name, _)| !name.is_empty()) {
        match names.iter_mut().find(|(known, _)| known == name) {
            Some((_, groups)) => groups.push(group),
            None => names.push((name.clone(), vec![group])),
        }
    }
    names
}

/// A part of the replacement of a match.
#[derive(Debug)]
enum Part<'r> {
    Text(&'r [u8]),
    /// The one of these groups that took part; 0 is the whole match.
    Groups(Vec<usize>),
    /// What comes before the match.
    Before,
    /// What comes after it.
    After,
}

/// A piece of a new text.
#[derive(Debug)]
enum Piece<'r> {
    Text(&'r [u8]),
    /// These units of the text searched.
    Cut(Range<usize>),
}

/// The text of `pieces`; `is_utf8` is whether those that are no cut have no lone surrogate.
fn joined(text: &Text<'_>, pieces: &[Piece<'_>], is_utf8: bool) -> Result<Vec<u8>, Failure> {
    let lengths = pieces.iter().map(|piece| match piece {
        Piece::Text(bytes) => bytes.len(),
        Piece::Cut(range) => range.len(),
    });
    let length = lengths.fold(0, usize::saturating_add);
    if length > MAX_LENGTH {
        return Err(Failure::TooLong);
    }
    let made: Vec<u16>;
    let whole: &[u16] = match &text.0 {
        Form::Ascii(text) if is_utf8 => return Ok(joined_ascii(text, pieces, length)),
        Form::Ascii(text) => {
            made = text.encode_utf16().collect();
            &made
        }
        Form::Units(units) => units,
    };
    // Two halves that become neighbours are one code point.
    let mut out = Vec::with_capacity(length);
    for piece in pieces {
        match piece {
            Piece::Text(bytes) => out.extend(units(bytes)),
            Piece::Cut(range) => out.extend_from_slice(&whole[range.clone()]),
        }
    }
    Ok(from_units(out, length))
}

fn joined_ascii(text: &str, pieces: &[Piece<'_>], length: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(length);
    for piece in pieces {
        out.extend_from_slice(match piece {
            Piece::Text(bytes) => bytes,
            Piece::Cut(range) => &text.as_bytes()[range.clone()],
        });
    }
    out
}

/// The value of `source`: `source` as it can be between two slashes.
#[must_use]
pub fn source_text(source: &[u8]) -> Vec<u8> {
    if source.is_empty() {
        return b"(?:)".to_vec();
    }
    let mut out = Vec::with_capacity(source.len());
    let (mut in_class, mut is_escaped) = (false, false);
    let mut left = source;
    while let Some(&byte) = left.first() {
        let (escape, length): (&[u8], usize) = match left {
            [b'\n', ..] => (b"n", 1),
            [b'\r', ..] => (b"r", 1),
            [0xE2, 0x80, 0xA8, ..] => (b"u2028", 3),
            [0xE2, 0x80, 0xA9, ..] => (b"u2029", 3),
            [b'/', ..] if !in_class => (b"/", 1),
            _ => (&[], 1),
        };
        if escape.is_empty() {
            out.push(byte);
        } else {
            // A backslash that is already there serves.
            out.extend_from_slice(if is_escaped { b"" } else { b"\\" });
            out.extend_from_slice(escape);
        }
        in_class = if is_escaped { in_class } else { byte == b'[' || in_class && byte != b']' };
        is_escaped = byte == b'\\' && !is_escaped;
        left = &left[length..];
    }
    out
}

/// `RegExp.escape(text)`.
#[must_use]
pub fn escape(text: &[u8]) -> Vec<u8> {
    let mut out = String::with_capacity(text.len());
    for (i, point) in code_points(text).enumerate() {
        match char::from_u32(point) {
            Some('\t') => out.push_str("\\t"),
            Some('\n') => out.push_str("\\n"),
            Some('\u{B}') => out.push_str("\\v"),
            Some('\u{C}') => out.push_str("\\f"),
            Some('\r') => out.push_str("\\r"),
            Some(c @ ('^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/')) => {
                out.extend(['\\', c]);
            }
            Some(c) if !is_escaped_by_number(c, i == 0) => out.push(c),
            _ => out.push_str(&by_number(point)),
        }
    }
    out.into_bytes()
}

fn is_escaped_by_number(c: char, is_first: bool) -> bool {
    let is_name = c == '_' || c.is_ascii_alphanumeric();
    // U+0085 is white space for Unicode and not for ECMAScript.
    let is_space = c == '\u{FEFF}' || c.is_whitespace() && c != '\u{85}';
    is_space || is_name && is_first && c != '_' || !is_name && c.is_ascii_punctuation()
}

fn by_number(point: u32) -> String {
    if point < 0x100 { format!("\\x{point:02x}") } else { format!("\\u{point:04x}") }
}
