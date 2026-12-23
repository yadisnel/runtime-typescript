//! The patterns of two dates together, `5–7 jul 2020`. They follow `DateIntervalFormat` of ICU, whose choice between the
//! patterns of a locale and the two dates in full depends on each step.

use std::collections::BTreeMap;

use rt_cldr::Bundle;

use super::Moment;
use super::skeleton::{Hours, Item, Patterns, field_of, items, quoted, standard};

/// The largest field in which two dates differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Difference {
    Era,
    Year,
    Month,
    Day,
    HalfDay,
    Hour,
    Minute,
    Second,
    Millisecond,
}

/// How far a field is from another skeleton that has it, or has it not, or writes it with letters and not with a number.
const OTHER_FIELD: usize = 0x1000;
const OTHER_KIND: usize = 0x100;
/// The date before a time whose days differ.
const SHORT_DATE: &str = "yMd";
/// The longest names of a year, a month and a weekday in the table of a locale.
const LONGEST_YEAR: usize = 4;
const LONGEST_NAME: usize = 5;

impl Difference {
    /// The one between two moments, if there is any.
    pub(super) fn between(from: &Moment, to: &Moment) -> Option<Difference> {
        let is_afternoon = |moment: &Moment| moment.hour >= 12;
        let month = |moment: &Moment| (moment.day.month, moment.day.is_leap_month);
        [
            (Difference::Era, from.day.era != to.day.era),
            (Difference::Year, from.day.year != to.day.year),
            (Difference::Month, month(from) != month(to)),
            (Difference::Day, from.day.day != to.day.day),
            (Difference::HalfDay, is_afternoon(from) != is_afternoon(to)),
            (Difference::Hour, from.hour != to.hour),
            (Difference::Minute, from.minute != to.minute),
            (Difference::Second, from.second != to.second),
            (Difference::Millisecond, from.millisecond != to.millisecond),
        ]
        .into_iter()
        .find_map(|(difference, differs)| differs.then_some(difference))
    }

    /// Whether a pattern of these letters writes nothing as small as this field.
    fn is_ignored(self, letters: impl Iterator<Item = char>) -> bool {
        letters.map(smallest).all(|smallest| self > smallest)
    }

    /// The letter that the table of a locale has for it.
    fn letters(self) -> &'static [&'static str] {
        match self {
            Difference::Era => &["G"],
            Difference::Year => &["y"],
            Difference::Month => &["M"],
            Difference::Day => &["d"],
            Difference::HalfDay => &["a", "B"],
            Difference::Hour => &["h", "H"],
            Difference::Minute => &["m"],
            Difference::Second | Difference::Millisecond => &[],
        }
    }

    fn is_in_a_day(self) -> bool {
        self >= Difference::HalfDay
    }
}

/// The smallest difference that a letter shows.
fn smallest(letter: char) -> Difference {
    match letter {
        'y' | 'Y' | 'u' | 'U' | 'r' => Difference::Year,
        'M' | 'L' | 'Q' | 'q' | 'w' | 'F' => Difference::Month,
        'd' | 'E' | 'e' | 'c' | 'D' | 'g' | 'W' => Difference::Day,
        'a' => Difference::HalfDay,
        'h' | 'H' | 'k' | 'K' => Difference::Hour,
        'm' => Difference::Minute,
        's' => Difference::Second,
        'S' | 'A' => Difference::Millisecond,
        _ => Difference::Era,
    }
}

/// How two dates are written.
#[derive(Clone, Debug)]
pub(super) enum Together {
    /// The first with a pattern and the second with another that goes on.
    Parts(String, String),
    /// Each one whole with this pattern, in the pattern of two of the locale.
    Whole(String),
}

/// How two dates are written, by the largest field that differs.
#[derive(Clone, Debug)]
pub(super) struct Intervals {
    by_difference: BTreeMap<Difference, Together>,
    /// The pattern of a date.
    single: String,
    /// The pattern of a day and the one of a time, for two times of the same day.
    date_and_time: Option<(String, String)>,
    /// `{1}, {0}`.
    joint: String,
    /// `{0} – {1}`.
    pub(super) fallback: String,
}

/// What to do with two dates.
#[derive(Clone, Debug)]
pub(super) enum Plan {
    /// They are the same with the fields that are written.
    Same,
    /// Two patterns, one after the other.
    Parts(String, String),
    /// Each one with this pattern. The first of the others is a pattern of a date with `{0}` for the two.
    Whole(String, Option<String>),
}

/// The letters of the date and of the time of a skeleton, as they were asked for and as the tables have them.
#[derive(Clone, Debug, Default)]
struct Halves {
    date: String,
    usual_date: String,
    time: String,
    usual_time: String,
}

fn count(skeleton: &str, letter: char) -> usize {
    skeleton.chars().filter(|own| *own == letter).count()
}

impl Halves {
    fn of(skeleton: &str) -> Halves {
        let mut halves = Halves::default();
        let mut hour = None;
        let has_hour = skeleton.contains(['h', 'H', 'k', 'K']);
        for letter in skeleton.chars() {
            match letter {
                'E' | 'd' | 'M' | 'y' => halves.date.push(letter),
                'h' | 'H' | 'k' | 'K' => {
                    // Only once: how long it is does not choose the pattern.
                    halves.time.extend(hour.is_none().then_some(letter));
                    hour = Some(letter);
                }
                'a' | 'b' | 'm' | 'z' | 'v' => halves.time.push(letter),
                // ICU leaves out the offset of a zone.
                'O' => {}
                // The names of the parts of the day in full become the short ones, as in ICU.
                'B' if has_hour && count(skeleton, 'B') == 4 && halves.time.contains('B') => {}
                'B' | 's' | 'S' | 'V' | 'Z' | 'A' => {
                    halves.time.push(letter);
                    halves.usual_time.push(letter);
                }
                _ => {
                    halves.date.push(letter);
                    halves.usual_date.push(letter);
                }
            }
        }
        let mut usual = |letter: char, count: usize| {
            halves.usual_date.extend(std::iter::repeat_n(letter, count));
        };
        usual('y', count(skeleton, 'y').min(LONGEST_YEAR));
        usual(
            'M',
            match count(skeleton, 'M') {
                0 => 0,
                1 | 2 => 1,
                letters => letters.min(LONGEST_NAME),
            },
        );
        usual(
            'E',
            match count(skeleton, 'E') {
                0 => 0,
                1..=3 => 1,
                letters => letters.min(LONGEST_NAME),
            },
        );
        usual('d', count(skeleton, 'd').min(1));
        halves.usual_time.extend(hour);
        halves.usual_time.extend(['m', 'z', 'v'].into_iter().filter(|letter| skeleton.contains(*letter)));
        halves
    }
}

/// How near a skeleton of the table is to one that was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nearness {
    Same,
    /// Only the lengths differ.
    Lengths,
    /// Some letters mean the same.
    Letters,
    /// A field differs.
    Fields,
}

/// The table of a locale: the patterns by skeleton and by the letter of the largest difference.
struct Known<'a>(BTreeMap<&'a str, BTreeMap<&'a str, &'a str>>);

impl<'a> Known<'a> {
    fn new(texts: &Bundle<'a>, path: &str) -> Known<'a> {
        let mut known: BTreeMap<&str, BTreeMap<&str, &str>> = BTreeMap::new();
        for table in texts.tables(&format!("{path}/intervalFormats")) {
            for (skeleton, patterns) in table.iter() {
                let Some(patterns) = patterns.as_table() else { continue };
                let own = known.entry(skeleton).or_default();
                for (letter, pattern) in patterns.iter() {
                    if let Some(pattern) = pattern.as_str() {
                        own.entry(letter).or_insert(pattern);
                    }
                }
            }
        }
        Known(known)
    }

    fn get(&self, skeleton: &str, difference: Difference) -> Option<&'a str> {
        let patterns = self.0.get(skeleton)?;
        difference.letters().iter().find_map(|letter| patterns.get(letter).copied())
    }

    /// The nearest skeleton of the table to `asked`.
    fn nearest(&self, asked: &str) -> Option<(&'a str, Nearness)> {
        let replaced: String = asked
            .chars()
            .filter_map(|letter| match letter {
                'z' => Some('v'),
                'k' => Some('H'),
                'K' => Some('h'),
                'a' | 'b' => None,
                letter => Some(letter),
            })
            .collect();
        let mut nearest: Option<(&str, usize, Nearness)> = None;
        for skeleton in self.0.keys() {
            let (distance, nearness) = distance(&replaced, skeleton);
            if nearest.is_none_or(|(_, best, _)| distance < best) {
                nearest = Some((skeleton, distance, nearness));
            }
        }
        let has_other_letters = replaced != asked;
        nearest.map(|(skeleton, _, nearness)| match nearness {
            Nearness::Same | Nearness::Lengths if has_other_letters => (skeleton, Nearness::Letters),
            nearness => (skeleton, nearness),
        })
    }
}

fn distance(asked: &str, skeleton: &str) -> (usize, Nearness) {
    let (mut distance, mut nearness) = (0, Nearness::Same);
    let letters: std::collections::BTreeSet<char> = asked.chars().chain(skeleton.chars()).collect();
    for letter in letters {
        let (wanted, given) = (count(asked, letter), count(skeleton, letter));
        if wanted == given {
            continue;
        }
        if wanted == 0 || given == 0 {
            distance += OTHER_FIELD;
            nearness = Nearness::Fields;
            continue;
        }
        if nearness == Nearness::Same {
            nearness = Nearness::Lengths;
        }
        let is_other_kind = letter == 'M' && (wanted <= 2) != (given <= 2);
        distance += if is_other_kind { OTHER_KIND } else { wanted.abs_diff(given) };
    }
    (distance, nearness)
}

/// `pattern`, which is for `skeleton`, with the lengths of the fields of `asked`.
fn with_lengths(pattern: &str, skeleton: &str, asked: &str, nearness: Nearness) -> String {
    let meant = |letter: char| match letter {
        'v' if asked.contains('z') => 'z',
        'h' if asked.contains('K') => 'K',
        'H' if asked.contains('k') => 'k',
        letter => letter,
    };
    let mut adjusted = String::new();
    for item in items(pattern) {
        let (letter, length) = match item {
            Item::Literal(text) => {
                adjusted.push_str(&quoted(&text));
                continue;
            }
            Item::Field(letter, length) => (if nearness == Nearness::Letters { meant(letter) } else { letter }, length),
        };
        let of_skeleton = if letter == 'L' { 'M' } else { letter };
        let given = if of_skeleton == 'a' { 1 } else { count(skeleton, of_skeleton) };
        let wanted = count(asked, of_skeleton);
        let length = if given == length && wanted > given { wanted } else { length };
        adjusted.extend(std::iter::repeat_n(letter, length));
    }
    adjusted
}

/// The pattern in two, the second from the first field that comes again.
fn split(pattern: &str) -> Together {
    let mut seen: Vec<char> = Vec::new();
    let mut parts = [String::new(), String::new()];
    let mut at = 0;
    for item in items(pattern) {
        match item {
            Item::Literal(text) => parts[at] += &quoted(&text),
            Item::Field(letter, count) => {
                if seen.contains(&letter) {
                    at = 1;
                }
                seen.push(letter);
                parts[at].extend(std::iter::repeat_n(letter, count));
            }
        }
    }
    let [first, second] = parts;
    Together::Parts(first, second)
}

/// The state of the choice.
struct Choice<'c, 'a> {
    known: Known<'a>,
    patterns: &'c Patterns,
    chosen: BTreeMap<Difference, Together>,
}

impl<'a> Choice<'_, 'a> {
    fn whole(&mut self, difference: Difference, skeleton: &str) {
        self.chosen.insert(difference, Together::Whole(self.patterns.best(skeleton, Hours::AsInPattern)));
    }

    /// The dates of the days before a time without them.
    fn times_of_other_days(&mut self, time: &str) {
        let skeleton = format!("{SHORT_DATE}{time}");
        for difference in [Difference::Day, Difference::Month, Difference::Year] {
            self.whole(difference, &skeleton);
        }
        self.whole(Difference::Era, &format!("G{skeleton}"));
    }

    /// Takes the patterns of the table for `usual`, the date or the time. `None` when no skeleton has its fields.
    fn of_table(&mut self, usual: &str, is_time: bool) -> Option<()> {
        let (best, nearness) = self.known.nearest(usual)?;
        if nearness == Nearness::Fields {
            return None;
        }
        if is_time {
            for difference in [Difference::Minute, Difference::Hour, Difference::HalfDay] {
                self.of_skeleton(difference, usual, best, nearness);
            }
            return Some(());
        }
        let (mut asked, mut best, mut nearness) = (usual.to_owned(), best, nearness);
        for difference in [Difference::Day, Difference::Month, Difference::Year, Difference::Era] {
            let longer = self.of_skeleton(difference, &asked, best, nearness);
            // As in ICU, only the month added to a day goes on to the next fields.
            if let Some(longer) = longer.filter(|_| difference == Difference::Month) {
                (asked, best, nearness) = longer;
            }
        }
        Some(())
    }

    /// Takes the pattern of the skeleton `best` for a difference. When the skeleton has no such field and one with it
    /// does, it gives that one.
    fn of_skeleton(
        &mut self,
        difference: Difference,
        asked: &str,
        best: &'a str,
        nearness: Nearness,
    ) -> Option<(String, &'a str, Nearness)> {
        if let Some(pattern) = self.known.get(best, difference) {
            self.take(difference, pattern, (best, asked, nearness));
            return None;
        }
        if difference.is_ignored(best.chars()) {
            return None;
        }
        if difference == Difference::HalfDay {
            let pattern = self.known.get(best, Difference::Hour)?;
            self.take(difference, pattern, (best, asked, nearness));
            return None;
        }
        let letter = difference.letters().first().filter(|_| !difference.is_in_a_day())?;
        let (longer, longer_best) = (format!("{letter}{asked}"), format!("{letter}{best}"));
        let own = self.known.0.get_key_value(longer_best.as_str()).map(|(own, _)| (*own, nearness));
        let own = own.filter(|(own, _)| self.known.get(own, difference).is_some());
        let near = || self.known.nearest(&longer_best).filter(|_| nearness == Nearness::Same);
        let (own, nearness) = own.or_else(near).filter(|(_, nearness)| *nearness != Nearness::Fields)?;
        let pattern = self.known.get(own, difference)?;
        self.take(difference, pattern, (own, &longer, nearness));
        Some((longer, own, nearness))
    }

    fn take(&mut self, difference: Difference, pattern: &str, (best, asked, nearness): (&str, &str, Nearness)) {
        let pattern = match nearness {
            Nearness::Same => pattern.to_owned(),
            _ => with_lengths(pattern, best, asked, nearness),
        };
        self.chosen.insert(difference, split(&pattern));
    }

    /// Puts a date before the times of the same day.
    fn put_date(&mut self, date: &str, joint: &str) {
        for difference in [Difference::HalfDay, Difference::Hour, Difference::Minute] {
            if let Some(Together::Parts(first, second)) = self.chosen.get(&difference) {
                let time = first.clone() + second;
                self.chosen.insert(difference, split(&joint.replace("{1}", date).replace("{0}", &time)));
            }
        }
    }
}

impl Intervals {
    /// Those of a locale for the fields of `skeleton` in a calendar of CLDR.
    pub(super) fn new(texts: &Bundle<'_>, calendar: &str, patterns: &Patterns, skeleton: &str) -> Intervals {
        let path = format!("calendar/{calendar}");
        let halves = Halves::of(skeleton);
        let joint = standard(texts, "calendar/gregorian", 8).0.to_owned();
        let mut choice = Choice { known: Known::new(texts, &path), patterns, chosen: BTreeMap::new() };
        let (has_date, has_time) = (!halves.date.is_empty(), !halves.time.is_empty());
        let usual = if halves.usual_time.is_empty() { &halves.usual_date } else { &halves.usual_time };
        let has_near = choice.known.nearest(usual).is_some();
        let found = choice.of_table(usual, !halves.usual_time.is_empty()).is_some();
        if has_time && !has_date {
            choice.times_of_other_days(&halves.time);
        } else if has_time && found {
            let mut longer = skeleton.to_owned();
            let missing =
                [(Difference::Day, 'd'), (Difference::Month, 'M'), (Difference::Year, 'y'), (Difference::Era, 'G')];
            for (difference, letter) in missing {
                if !halves.date.contains(letter) {
                    longer.insert(0, letter);
                    choice.whole(difference, &longer);
                }
            }
            choice.put_date(&patterns.best(&halves.date, Hours::AsInPattern), &joint);
        }
        let best = |skeleton: &str| patterns.best(skeleton, Hours::AsInPattern);
        let date_and_time =
            (has_date && has_time && has_near).then(|| (best(&halves.usual_date), best(&halves.usual_time)));
        let fallback = texts.str(&format!("{path}/intervalFormats/fallback")).unwrap_or("{0} – {1}").to_owned();
        Intervals { by_difference: choice.chosen, single: best(skeleton), date_and_time, joint, fallback }
    }

    /// How to write two moments.
    pub(super) fn plan(&self, from: &Moment, to: &Moment) -> Plan {
        let Some(difference) = Difference::between(from, to) else { return Plan::Same };
        match self.by_difference.get(&difference) {
            Some(Together::Parts(first, second)) => return Plan::Parts(first.clone(), second.clone()),
            Some(Together::Whole(pattern)) => return Plan::Whole(pattern.clone(), None),
            None => {}
        }
        let letters = items(&self.single).into_iter().filter_map(|item| match item {
            Item::Field(letter, _) => field_of(letter).map(|_| letter),
            Item::Literal(_) => None,
        });
        if difference.is_ignored(letters) {
            return Plan::Same;
        }
        match &self.date_and_time {
            Some((date, time)) if difference.is_in_a_day() => {
                Plan::Whole(time.clone(), Some(self.joint.replace("{1}", date)))
            }
            _ => Plan::Whole(self.single.clone(), None),
        }
    }
}
