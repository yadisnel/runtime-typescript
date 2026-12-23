//! The pattern of a locale for a set of fields: `yMMMd` is `d MMM y` in Spanish. It follows the generator of patterns
//! of ICU, whose choices depend on the order of the patterns too.

use rt_cldr::{Bundle, Value};

/// The fields of a pattern, in the order of ICU.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Field {
    Era,
    Year,
    Quarter,
    Month,
    WeekOfYear,
    WeekOfMonth,
    Weekday,
    DayOfYear,
    WeekdayInMonth,
    Day,
    DayPeriod,
    Hour,
    Minute,
    Second,
    Fraction,
    Zone,
}

const FIELDS: usize = 16;
/// The kinds of a field that is written with letters. A number has the kind `NUMERIC` and its length.
const NARROW: i32 = -0x101;
const SHORTER: i32 = -0x102;
const SHORT: i32 = -0x103;
const LONG: i32 = -0x104;
const NUMERIC: i32 = 0x100;
/// How far apart two letters of the same field are.
const DELTA: i32 = 0x10;
/// How far a pattern is with a field that nobody asked for, or without one.
const EXTRA: i32 = 0x10000;
const MISSING: i32 = 0x1000;

/// The fields of the date.
const DATE: u32 = (1 << Field::DayPeriod as u32) - 1;
const FRACTION: u32 = 1 << Field::Fraction as u32;
const SECONDS: u32 = FRACTION | 1 << Field::Second as u32;

/// The letters of a field: the letter, its field, its kind and the shortest that is so.
type Row = (char, Field, i32, usize);

#[rustfmt::skip]
const ROWS: [Row; 74] = [
    ('G', Field::Era, SHORT, 1), ('G', Field::Era, LONG, 4), ('G', Field::Era, NARROW, 5),
    ('y', Field::Year, NUMERIC, 1), ('Y', Field::Year, NUMERIC + DELTA, 1), ('u', Field::Year, NUMERIC + 2 * DELTA, 1),
    ('r', Field::Year, NUMERIC + 3 * DELTA, 1),
    ('U', Field::Year, SHORT, 1), ('U', Field::Year, LONG, 4), ('U', Field::Year, NARROW, 5),
    ('Q', Field::Quarter, NUMERIC, 1), ('Q', Field::Quarter, SHORT, 3), ('Q', Field::Quarter, LONG, 4),
    ('Q', Field::Quarter, NARROW, 5),
    ('q', Field::Quarter, NUMERIC + DELTA, 1), ('q', Field::Quarter, SHORT - DELTA, 3),
    ('q', Field::Quarter, LONG - DELTA, 4), ('q', Field::Quarter, NARROW - DELTA, 5),
    ('M', Field::Month, NUMERIC, 1), ('M', Field::Month, SHORT, 3), ('M', Field::Month, LONG, 4),
    ('M', Field::Month, NARROW, 5),
    ('L', Field::Month, NUMERIC + DELTA, 1), ('L', Field::Month, SHORT - DELTA, 3), ('L', Field::Month, LONG - DELTA, 4),
    ('L', Field::Month, NARROW - DELTA, 5),
    ('w', Field::WeekOfYear, NUMERIC, 1), ('W', Field::WeekOfMonth, NUMERIC, 1),
    ('E', Field::Weekday, SHORT, 1), ('E', Field::Weekday, LONG, 4), ('E', Field::Weekday, NARROW, 5),
    ('E', Field::Weekday, SHORTER, 6),
    ('c', Field::Weekday, NUMERIC + 2 * DELTA, 1), ('c', Field::Weekday, SHORT - 2 * DELTA, 3),
    ('c', Field::Weekday, LONG - 2 * DELTA, 4), ('c', Field::Weekday, NARROW - 2 * DELTA, 5),
    ('c', Field::Weekday, SHORTER - 2 * DELTA, 6),
    ('e', Field::Weekday, NUMERIC + DELTA, 1), ('e', Field::Weekday, SHORT - DELTA, 3),
    ('e', Field::Weekday, LONG - DELTA, 4), ('e', Field::Weekday, NARROW - DELTA, 5),
    ('e', Field::Weekday, SHORTER - DELTA, 6),
    ('d', Field::Day, NUMERIC, 1), ('g', Field::Day, NUMERIC + DELTA, 1),
    ('D', Field::DayOfYear, NUMERIC, 1), ('F', Field::WeekdayInMonth, NUMERIC, 1),
    ('a', Field::DayPeriod, SHORT, 1), ('a', Field::DayPeriod, LONG, 4), ('a', Field::DayPeriod, NARROW, 5),
    ('b', Field::DayPeriod, SHORT - DELTA, 1), ('b', Field::DayPeriod, LONG - DELTA, 4),
    ('b', Field::DayPeriod, NARROW - DELTA, 5),
    ('B', Field::DayPeriod, SHORT - 3 * DELTA, 1), ('B', Field::DayPeriod, LONG - 3 * DELTA, 4),
    ('B', Field::DayPeriod, NARROW - 3 * DELTA, 5),
    ('H', Field::Hour, NUMERIC + 10 * DELTA, 1), ('k', Field::Hour, NUMERIC + 11 * DELTA, 1),
    ('h', Field::Hour, NUMERIC, 1), ('K', Field::Hour, NUMERIC + DELTA, 1),
    ('m', Field::Minute, NUMERIC, 1), ('s', Field::Second, NUMERIC, 1), ('A', Field::Second, NUMERIC + DELTA, 1),
    ('S', Field::Fraction, NUMERIC, 1),
    ('v', Field::Zone, SHORT - 2 * DELTA, 1), ('v', Field::Zone, LONG - 2 * DELTA, 4),
    ('z', Field::Zone, SHORT, 1), ('z', Field::Zone, LONG, 4),
    ('Z', Field::Zone, NARROW - DELTA, 1), ('Z', Field::Zone, LONG - DELTA, 4), ('Z', Field::Zone, SHORT - DELTA, 5),
    ('O', Field::Zone, SHORT - DELTA, 1), ('O', Field::Zone, LONG - DELTA, 4),
    ('V', Field::Zone, SHORT - DELTA, 1), ('V', Field::Zone, LONG - DELTA, 2),
];

/// The patterns of a field alone, before those of the locale.
const CANONICAL: [&str; 16] = ["G", "y", "Q", "M", "w", "W", "E", "d", "D", "F", "a", "H", "m", "s", "S", "v"];

/// What ICU calls the fraction of a second, which has no name in CLDR.
const FRACTION_NAME: &str = "F14";

/// The names of the fields in `appendItems` and in the names of fields of CLDR.
const APPENDED: [(&str, &str); FIELDS] = [
    ("Era", "era"),
    ("Year", "year"),
    ("Quarter", "quarter"),
    ("Month", "month"),
    ("Week", "week"),
    ("*", "weekOfMonth"),
    ("Day-Of-Week", "weekday"),
    ("*", "dayOfYear"),
    ("*", "weekdayOfMonth"),
    ("Day", "day"),
    ("*", "dayperiod"),
    ("Hour", "hour"),
    ("Minute", "minute"),
    ("Second", "second"),
    ("*", ""),
    ("Timezone", "zone"),
];

/// A piece of a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Item {
    /// A letter and how many times it is.
    Field(char, usize),
    /// What is written as it is.
    Literal(String),
}

/// The pieces of `pattern`. Two quotes are one, and what is between two of them is written as it is.
pub(super) fn items(pattern: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut push = |c: char, is_letter: bool| match items.last_mut() {
        Some(Item::Field(letter, count)) if is_letter && *letter == c => *count += 1,
        Some(Item::Literal(text)) if !is_letter => text.push(c),
        _ if is_letter => items.push(Item::Field(c, 1)),
        _ => items.push(Item::Literal(c.to_string())),
    };
    let mut chars = pattern.chars().peekable();
    let mut is_quoted = false;
    while let Some(c) = chars.next() {
        if c != '\'' {
            push(c, !is_quoted && c.is_ascii_alphabetic());
        } else if chars.next_if_eq(&'\'').is_some() {
            push('\'', false);
        } else {
            is_quoted = !is_quoted;
        }
    }
    items
}

/// The fields of a pattern as a request of them.
pub(super) fn skeleton_of(items: &[Item]) -> String {
    Skeleton::of_items(items).text()
}

/// The row of a letter that is `count` times.
fn row(letter: char, count: usize) -> Option<&'static Row> {
    ROWS.iter().rev().find(|row| row.0 == letter && row.3 <= count)
}

/// The field of a letter.
pub(super) fn field_of(letter: char) -> Option<Field> {
    row(letter, usize::MAX).map(|row| row.1)
}

/// The fields that a pattern or a request has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Skeleton {
    /// The kind of each field, 0 without it.
    kinds: [i32; FIELDS],
    /// The letter of each field and how many times it is.
    written: [Option<(char, usize)>; FIELDS],
    /// The same with the shortest of its kind.
    base: [Option<(char, usize)>; FIELDS],
    /// Whether nobody asked for the part of the day.
    has_added_period: bool,
}

impl Skeleton {
    fn of(pattern: &str) -> Skeleton {
        Skeleton::of_items(&items(pattern))
    }

    fn of_items(items: &[Item]) -> Skeleton {
        let mut skeleton = Skeleton::default();
        for item in items {
            if let Item::Field(letter, count) = item {
                skeleton.add(*letter, *count);
            }
        }
        let has = |skeleton: &Skeleton, field: Field| skeleton.written[field as usize].is_some();
        if has(&skeleton, Field::Minute) && has(&skeleton, Field::Fraction) && !has(&skeleton, Field::Second) {
            skeleton.add('s', 1);
        }
        // An hour of 12 needs a part of the day, and one of 24 has none.
        match skeleton.written[Field::Hour as usize] {
            Some(('h' | 'K', _)) if !has(&skeleton, Field::DayPeriod) => {
                skeleton.add('a', 1);
                skeleton.has_added_period = true;
            }
            Some(('H' | 'k', _)) => skeleton.remove(Field::DayPeriod),
            _ => {}
        }
        skeleton
    }

    fn add(&mut self, letter: char, count: usize) {
        let Some((_, field, kind, shortest)) = row(letter, count).copied() else { return };
        let at = field as usize;
        self.kinds[at] = if kind > 0 { kind + i32::try_from(count).unwrap_or(i32::MAX - kind) } else { kind };
        self.written[at] = Some((letter, count));
        self.base[at] = Some((letter, shortest));
    }

    fn remove(&mut self, field: Field) {
        let at = field as usize;
        (self.kinds[at], self.written[at], self.base[at]) = (0, None, None);
    }

    fn mask(&self) -> u32 {
        self.kinds.iter().enumerate().filter(|(_, kind)| **kind != 0).fold(0, |mask, (at, _)| mask | 1 << at)
    }

    /// How many times the letter of a field is, 0 without it.
    pub(super) fn count(&self, field: Field) -> usize {
        self.written[field as usize].map_or(0, |(_, count)| count)
    }

    /// The letters that were asked for, in the order of the fields.
    pub(super) fn text(&self) -> String {
        let asked = |at: usize| !self.has_added_period || at != Field::DayPeriod as usize;
        let letters = self.written.iter().enumerate().filter(|(at, _)| asked(*at)).filter_map(|(_, written)| *written);
        letters.flat_map(|(letter, count)| std::iter::repeat_n(letter, count)).collect()
    }

    /// How far `other` is when only the fields of `mask` count, and which fields it misses and has in excess.
    fn distance(&self, other: &Skeleton, mask: u32) -> Distance {
        let mut distance = Distance::default();
        for at in 0..FIELDS {
            let asked = if mask & 1 << at == 0 { 0 } else { self.kinds[at] };
            let given = other.kinds[at];
            if asked == given {
                continue;
            }
            if asked == 0 {
                distance.is_extra = true;
                distance.steps += EXTRA;
            } else if given == 0 {
                distance.missing |= 1 << at;
                distance.steps += MISSING;
            } else {
                distance.steps += (asked - given).abs();
            }
        }
        distance
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Distance {
    steps: i32,
    missing: u32,
    is_extra: bool,
}

/// A pattern and the fields it is for.
#[derive(Clone, Debug)]
struct Entry {
    skeleton: Skeleton,
    pattern: String,
    /// Whether CLDR says the fields, and they do not come from the pattern.
    is_said: bool,
}

/// The patterns of a locale in a calendar.
#[derive(Clone, Debug)]
pub(super) struct Patterns {
    entries: Vec<Entry>,
    /// How each field is added to a pattern without it, by field.
    appended: Vec<String>,
    /// The name of each field.
    names: Vec<String>,
    /// How a date and a time go together, from the longest to the shortest.
    pub(super) joined: [String; 4],
    decimal: String,
}

/// Which length the hours of a pattern get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hours {
    AsAsked,
    AsInPattern,
}

/// The pattern at `at` of the list of those of a calendar, with the numbering system of its fields if it has its own.
pub(super) fn standard<'a>(texts: &Bundle<'a>, path: &str, at: usize) -> (&'a str, Option<&'a str>) {
    match texts.get(&format!("{path}/DateTimePatterns/{at}")) {
        Some(Value::Str(pattern)) => (pattern, None),
        Some(Value::Array(both)) => {
            (both.get(0).and_then(Value::as_str).unwrap_or_default(), both.get(1).and_then(Value::as_str))
        }
        _ => ("", None),
    }
}

/// How a date of a length, from 0 to 3, goes with a time. The joints with a word (`a las`) are those that the locale has
/// for this very calendar, or those of the Gregorian one.
pub(super) fn joint<'a>(texts: &Bundle<'a>, calendar: &str, length: usize) -> &'a str {
    let own = texts.tables(&format!("calendar/{calendar}"));
    let own = own.iter().find_map(|table| match table.get("DateTimePatterns%atTime")? {
        Value::Array(joints) => joints.get(length)?.as_str(),
        _ => None,
    });
    let gregorian = || texts.str(&format!("calendar/gregorian/DateTimePatterns%atTime/{length}"));
    own.or_else(gregorian).unwrap_or_else(|| standard(texts, &format!("calendar/{calendar}"), length + 9).0)
}

impl Patterns {
    /// The patterns of `calendar`, a table of CLDR. `decimal` goes between the seconds and their fraction.
    pub(super) fn new(texts: &Bundle<'_>, calendar: &str, decimal: &str) -> Patterns {
        let path = format!("calendar/{calendar}");
        let appended = APPENDED.iter().map(|(name, _)| {
            texts.str(&format!("{path}/appendItems/{name}")).unwrap_or("{0} \u{251c}{2}: {1}\u{2524}").to_owned()
        });
        let names = APPENDED
            .iter()
            .map(|(_, name)| texts.str(&format!("fields/{name}/dn")).unwrap_or(FRACTION_NAME).to_owned());
        let joined = [0, 1, 2, 3].map(|at| joint(texts, calendar, at).to_owned());
        let mut patterns = Patterns {
            entries: Vec::new(),
            appended: appended.collect(),
            names: names.collect(),
            joined,
            decimal: decimal.to_owned(),
        };
        for pattern in CANONICAL {
            patterns.add(pattern, None);
        }
        for length in 0..4 {
            patterns.add(standard(texts, &path, length + 4).0, None);
            patterns.add(standard(texts, &path, length).0, None);
        }
        let mut seen: Vec<&str> = Vec::new();
        for table in texts.tables(&format!("{path}/availableFormats")) {
            for (key, value) in table.iter() {
                if let Some(pattern) = value.as_str().filter(|_| !seen.contains(&key)) {
                    seen.push(key);
                    patterns.add(pattern, Some(key));
                }
            }
        }
        patterns
    }

    /// Adds a pattern, with the fields that CLDR says it is for or its own.
    fn add(&mut self, pattern: &str, said: Option<&str>) {
        let skeleton = Skeleton::of(said.unwrap_or(pattern));
        let of_base = self.entries.iter().find(|entry| entry.skeleton.base == skeleton.base);
        if said.is_none() && of_base.is_some_and(|entry| !entry.is_said) {
            return;
        }
        let same = self.entries.iter().find(|entry| entry.skeleton.written == skeleton.written);
        if same.is_some_and(|same| said.is_none() || same.is_said) {
            return;
        }
        let same_kind = self
            .entries
            .iter_mut()
            .find(|entry| entry.skeleton.base == skeleton.base && entry.skeleton.kinds == skeleton.kinds);
        if let Some(entry) = same_kind {
            pattern.clone_into(&mut entry.pattern);
            entry.is_said = said.is_some();
            return;
        }
        // The patterns are looked at by the first letter of their fields, capitals first.
        let first = |skeleton: &Skeleton| skeleton.base.iter().flatten().next().map(|(letter, _)| *letter);
        let at = self.entries.partition_point(|entry| first(&entry.skeleton) <= first(&skeleton));
        self.entries.insert(at, Entry { skeleton, pattern: pattern.to_owned(), is_said: said.is_some() });
    }

    /// The nearest pattern to the fields of `asked` in `mask`. Of two as near, the one with the fields that go first.
    fn nearest(&self, asked: &Skeleton, mask: u32) -> Option<(&Entry, Distance)> {
        let mut nearest: Option<(&Entry, Distance)> = None;
        for entry in &self.entries {
            let distance = asked.distance(&entry.skeleton, mask);
            let order = |distance: &Distance| (distance.steps, std::cmp::Reverse(distance.missing));
            if nearest.is_none_or(|(_, best)| order(&distance) < order(&best)) {
                nearest = Some((entry, distance));
            }
        }
        nearest
    }

    /// The pattern of the fields of `skeleton`.
    pub(super) fn best(&self, skeleton: &str, hours: Hours) -> String {
        let asked = Skeleton::of(skeleton);
        let Some((entry, distance)) = self.nearest(&asked, u32::MAX) else { return String::new() };
        if distance.missing == 0 && !distance.is_extra {
            return self.adjusted(&entry.pattern, entry, &asked, (hours, false));
        }
        let date = self.appending(&asked, asked.mask() & DATE, hours);
        let time = self.appending(&asked, asked.mask() & !DATE, hours);
        match (date, time) {
            (Some(date), Some(time)) => {
                let length = match asked.base[Field::Month as usize].map_or(0, |(_, count)| count) {
                    4 if asked.count(Field::Weekday) > 0 => 0,
                    4 => 1,
                    3 => 2,
                    _ => 3,
                };
                self.joined[length].replace("{1}", &date).replace("{0}", &time)
            }
            (date, time) => date.or(time).unwrap_or_default(),
        }
    }

    /// The pattern of the fields of `mask`, with one of those that the nearest one misses added.
    fn appending(&self, asked: &Skeleton, mask: u32, hours: Hours) -> Option<String> {
        if mask == 0 {
            return None;
        }
        let (entry, distance) = self.nearest(asked, mask)?;
        let mut pattern = self.adjusted(&entry.pattern, entry, asked, (hours, false));
        let mut missing = distance.missing;
        if missing & SECONDS == FRACTION && mask & SECONDS == SECONDS {
            pattern = self.adjusted(&pattern, entry, asked, (hours, true));
            missing &= !FRACTION;
        }
        if missing == 0 {
            return Some(pattern);
        }
        // As in ICU, what is still missing after this is left out.
        let (entry, distance) = self.nearest(asked, missing)?;
        let added = self.adjusted(&entry.pattern, entry, asked, (hours, false));
        if let Some(top) = (missing & !distance.missing).checked_ilog2() {
            let at = usize::try_from(top).unwrap_or_default();
            let whole = self.appended[at].replace("{1}", &added).replace("{2}", &quoted(&self.names[at]));
            pattern = whole.replace("{0}", &pattern);
        }
        Some(pattern)
    }

    /// `pattern`, found by `entry`, with the length of the fields that `asked` has. With `with_fraction` the seconds
    /// get the fraction.
    fn adjusted(
        &self,
        pattern: &str,
        entry: &Entry,
        asked: &Skeleton,
        (hours, with_fraction): (Hours, bool),
    ) -> String {
        let mut adjusted = String::new();
        for item in items(pattern) {
            let (letter, count) = match item {
                Item::Field(letter, count) => (letter, count),
                Item::Literal(text) => {
                    adjusted.push_str(&quoted(&text));
                    continue;
                }
            };
            let Some((_, field, kind, _)) = row(letter, count).copied() else { continue };
            if with_fraction && field == Field::Second {
                adjusted.extend(std::iter::repeat_n(letter, count));
                adjusted.push_str(&self.decimal);
                adjusted.extend(std::iter::repeat_n('S', asked.count(Field::Fraction)));
                continue;
            }
            let (letter, count) = match asked.written[field as usize] {
                Some((wanted, _)) if field == Field::Hour && hours == Hours::AsInPattern => (wanted, count),
                Some(wanted) => adjusted_field((letter, count), (field, kind), wanted, entry, asked),
                None => (letter, count),
            };
            adjusted.extend(std::iter::repeat_n(letter, count));
        }
        adjusted
    }
}

/// The letter `letter`, `count` times in the pattern of `entry`, as the request `wanted` changes it.
fn adjusted_field(
    (letter, count): (char, usize),
    (field, kind): (Field, i32),
    (wanted_letter, wanted_count): (char, usize),
    entry: &Entry,
    asked: &Skeleton,
) -> (char, usize) {
    // `E` and `EE` are the same as `EEE`.
    let wanted_count = if wanted_letter == 'E' { wanted_count.max(3) } else { wanted_count };
    let mut length = wanted_count;
    if matches!(field, Field::Minute | Field::Second) {
        length = count;
    } else if entry.is_said && !matches!(wanted_letter, 'c' | 'e') {
        let is_number = kind > 0;
        let wants_number = asked.kinds[field as usize] > 0;
        if entry.skeleton.count(field) == wanted_count || is_number != wants_number {
            length = count;
        }
    }
    let keeps_letter =
        matches!(field, Field::Hour | Field::Month | Field::Weekday) || (field == Field::Year && wanted_letter != 'Y');
    let letter = if keeps_letter { letter } else { wanted_letter };
    (letter, length)
}

/// A text as it is written in a pattern.
pub(super) fn quoted(text: &str) -> String {
    let text = text.replace('\'', "''");
    if text.contains(|c: char| c.is_ascii_alphabetic()) { format!("'{text}'") } else { text }
}
