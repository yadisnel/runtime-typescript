//! The plural rules of CLDR (UTS #35): which form of a noun goes with a number, and with a range of numbers.

use rt_cldr::{Array, Bundles, Table, Value};

use super::decimal::Shown;

/// The plural categories of CLDR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    /// No things, in Arabic, Latvian or Welsh.
    Zero,
    /// `1 day`, and `21 день` in Russian.
    One,
    /// The dual of Arabic or Slovenian.
    Two,
    /// `2 dny` in Czech.
    Few,
    /// `5 dni` in Polish, and `1 000 000 de jours` in French.
    Many,
    /// What no rule takes. Every locale has it.
    Other,
}

impl Category {
    /// Every category, in the order of `resolvedOptions().pluralCategories`.
    pub const ALL: [Category; 6] =
        [Category::Zero, Category::One, Category::Two, Category::Few, Category::Many, Category::Other];

    /// Its name in CLDR and in ECMA-402.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Category::Zero => "zero",
            Category::One => "one",
            Category::Two => "two",
            Category::Few => "few",
            Category::Many => "many",
            Category::Other => "other",
        }
    }

    fn named(name: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|category| category.name() == name)
    }
}

/// `type`: `3 days` or `the 3rd day`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// How many there are.
    Cardinal,
    /// Which one it is.
    Ordinal,
}

/// The digits of a whole number that the rules look at: every `%` of CLDR divides a power of ten below this one.
const DIGITS: usize = 18;

/// A whole number written with digits, of any length.
#[derive(Clone, Copy, Debug, Default)]
struct Whole {
    /// Its last [`DIGITS`] digits.
    low: u64,
    /// Whether it has others before that are not zeros.
    longer: bool,
}

impl Whole {
    fn new(digits: &str) -> Whole {
        let digits = digits.trim_start_matches('0');
        let cut = digits.len().saturating_sub(DIGITS);
        Whole { low: digits[cut..].parse().unwrap_or(0), longer: cut > 0 }
    }

    fn remainder(self, by: u64) -> Whole {
        Whole { low: self.low % by, longer: false }
    }

    fn is_in(self, low: u64, high: u64) -> bool {
        !self.longer && (low..=high).contains(&self.low)
    }
}

/// What the rules know about a number as it is shown (`n`, `i`, `v`, `f`, `t`, `w` and `e` of UTS #35).
#[derive(Clone, Copy, Debug, Default)]
pub struct Operands {
    integer: Whole,
    /// The digits after the point, and the same without the zeros at the end.
    fraction: Whole,
    trimmed: Whole,
    /// How many of each.
    fraction_len: u64,
    trimmed_len: u64,
    /// The power of ten of a compact number: 6 of `1.2M`. A negative one is in no range.
    exponent: Whole,
}

impl Operands {
    /// The operands of the digits of a number. Those of a compact one are the digits of the whole value and the power of
    /// ten that its suffix or its exponent stands for.
    #[must_use]
    pub fn new(shown: &Shown, exponent: i32) -> Operands {
        let trimmed = shown.fraction.trim_end_matches('0');
        Operands {
            integer: Whole::new(&shown.integer),
            fraction: Whole::new(&shown.fraction),
            trimmed: Whole::new(trimmed),
            fraction_len: shown.fraction.len() as u64,
            trimmed_len: trimmed.len() as u64,
            exponent: Whole { low: exponent.unsigned_abs().into(), longer: exponent < 0 },
        }
    }

    /// The operand of a letter; `None` when no whole number is equal to it.
    fn of(&self, letter: &str) -> Option<Whole> {
        let small = |low| Whole { low, longer: false };
        match letter {
            "n" => (self.trimmed_len == 0).then_some(self.integer),
            "i" => Some(self.integer),
            "f" => Some(self.fraction),
            "t" => Some(self.trimmed),
            "v" => Some(small(self.fraction_len)),
            "w" => Some(small(self.trimmed_len)),
            _ => Some(self.exponent),
        }
    }

    /// Whether `rule` says yes: `v = 0 and i % 10 = 2..4 and i % 100 != 12..14 or …`.
    fn follow(&self, rule: &str) -> bool {
        rule.split(" or ").any(|all| all.split(" and ").all(|relation| self.has(relation)))
    }

    fn has(&self, relation: &str) -> bool {
        let (left, right, wanted) = match relation.split_once("!=") {
            Some((left, right)) => (left, right, false),
            None => match relation.split_once('=') {
                Some((left, right)) => (left, right, true),
                None => return false,
            },
        };
        let (letter, by) = match left.split_once('%') {
            Some((letter, by)) => (letter, by.trim().parse().ok()),
            None => (left, None),
        };
        let value = self.of(letter.trim()).map(|value| by.map_or(value, |by| value.remainder(by)));
        let found =
            value.is_some_and(|value| right.split(',').filter_map(span).any(|(low, high)| value.is_in(low, high)));
        found == wanted
    }
}

/// `2..4` or `7`.
fn span(text: &str) -> Option<(u64, u64)> {
    let (low, high) = text.trim().split_once("..").unwrap_or((text.trim(), text.trim()));
    Some((low.parse().ok()?, high.parse().ok()?))
}

/// The plural rules of a locale.
#[derive(Clone, Debug)]
pub struct Plurals<'a> {
    /// The condition of each category that has one.
    rules: Vec<(Category, &'a str)>,
    /// The categories of the start, of the end and of the range.
    ranges: Vec<[Category; 3]>,
}

impl<'a> Plurals<'a> {
    /// The rules of a locale written as CLDR does (`pt_PT`). One without rules has the category `other` only.
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, kind: Kind) -> Plurals<'a> {
        let names = match kind {
            Kind::Cardinal => "locales",
            Kind::Ordinal => "locales_ordinals",
        };
        let rules = set_of(bundles, "plurals", names, locale).and_then(Value::as_table);
        let ranges = set_of(bundles, "pluralRanges", "locales", locale).and_then(Value::as_array);
        Plurals {
            rules: rules.into_iter().flat_map(Table::iter).filter_map(condition).collect(),
            ranges: ranges
                .into_iter()
                .flat_map(Array::iter)
                .filter_map(|triple| {
                    let triple = triple.as_array()?;
                    let category = |at| Category::named(triple.get(at)?.as_str()?);
                    Some([category(0)?, category(1)?, category(2)?])
                })
                .collect(),
        }
    }

    /// The category of a number.
    #[must_use]
    pub fn category(&self, operands: &Operands) -> Category {
        self.rules.iter().find(|(_, rule)| operands.follow(rule)).map_or(Category::Other, |(category, _)| *category)
    }

    /// The category of a range, from those of its ends.
    #[must_use]
    pub fn of_range(&self, start: Category, end: Category) -> Category {
        self.ranges.iter().find(|[from, to, _]| (*from, *to) == (start, end)).map_or(Category::Other, |[.., of]| *of)
    }

    /// The categories that the locale uses.
    #[must_use]
    pub fn categories(&self) -> Vec<Category> {
        Category::ALL
            .into_iter()
            .filter(|category| *category == Category::Other || self.rules.iter().any(|(of, _)| of == category))
            .collect()
    }
}

/// The condition of a rule, without the samples that follow it.
fn condition<'a>((name, rule): (&'a str, Value<'a>)) -> Option<(Category, &'a str)> {
    let condition = rule.as_str()?.split('@').next()?.trim();
    (!condition.is_empty()).then_some((Category::named(name)?, condition))
}

/// The set of rules that `table` gives to the locale, or to the one that is left without its last parts: `sr` for
/// `sr_Latn`. These tables do not follow the parents of the bundles, where `sr_Latn` inherits from the root.
fn set_of<'a>(bundles: &Bundles<'a>, table: &str, names: &str, locale: &str) -> Option<Value<'a>> {
    let table = bundles.supplemental(table)?;
    let names = table.get(names)?.as_table()?;
    let mut locales = std::iter::successors(Some(locale), |locale| Some(locale.rsplit_once('_')?.0));
    let set = locales.find_map(|locale| names.get(locale)?.as_str())?;
    table.get("rules")?.as_table()?.get(set)
}
