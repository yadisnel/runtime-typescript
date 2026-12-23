//! The patterns of compact numbers: `0K` for the thousands.

use std::collections::BTreeMap;

use super::affix::{Pattern, has_symbol};
use super::{Notation, NumberOptions, Numbers};
use crate::intl::decimal::{Decimal, Shown};
use crate::intl::plural::Category;

/// The key of the pattern of exactly one: `mille` of French, which has no digits.
const ONE: &str = "1";

#[derive(Clone, Debug)]
pub(super) struct Compact<'a> {
    /// The pattern of each plural category, by power of ten.
    patterns: BTreeMap<i32, BTreeMap<&'a str, &'a str>>,
}

impl<'a> Compact<'a> {
    pub(super) fn new(numbers: &Numbers<'_, 'a>, options: &NumberOptions<'_>) -> Option<Compact<'a>> {
        let Notation::Compact { long } = options.notation else { return None };
        let of = if has_symbol(options) { "currencyFormat" } else { "decimalFormat" };
        let widths: &[&str] = if long { &["patternsLong", "patternsShort"] } else { &["patternsShort"] };
        let found = widths.iter().flat_map(|width| [numbers.numbering, "latn"].map(|numbering| (numbering, *width)));
        found
            .map(|(numbering, width)| read(numbers, &format!("NumberElements/{numbering}/{width}/{of}")))
            .find(|patterns| !patterns.is_empty())
            .map(|patterns| Compact { patterns })
    }

    /// The patterns of a power of ten; one beyond the largest key has those of that key.
    fn patterns(&self, magnitude: i32) -> Option<(i32, &BTreeMap<&'a str, &'a str>)> {
        let largest = *self.patterns.last_key_value()?.0;
        let key = magnitude.min(largest);
        Some((key, self.patterns.get(&key)?))
    }

    /// The power of ten that is taken out of a number whose first digit is that of `10^magnitude`.
    pub(super) fn exponent(&self, magnitude: i32) -> i32 {
        let Some((key, all)) = self.patterns(magnitude) else { return 0 };
        let Some(pattern) = all.get("other") else { return 0 };
        let zeros = i32::try_from(Pattern::zeros(pattern)).unwrap_or(0);
        // A pattern of one digit without a suffix says that the number is written in full.
        if *pattern == "0" { 0 } else { key - zeros + 1 }
    }

    /// The power of ten of the first digit that is shown.
    pub(super) fn magnitude(value: &Decimal, shown: &Shown, exponent: i32) -> i32 {
        if value.is_zero() || shown.is_zero() { 0 } else { super::digits_of(shown) - 1 + exponent }
    }

    /// The pattern of a number, `None` if it has nothing but the digits. `is_one` says that they are exactly one.
    pub(super) fn pattern(&self, magnitude: i32, category: Category, is_one: bool) -> Option<Pattern> {
        let (_, all) = self.patterns(magnitude)?;
        let text = all.get(ONE).filter(|_| is_one).or_else(|| all.get(category.name())).or_else(|| all.get("other"))?;
        (*text != "0").then(|| Pattern::parse(text).of_compact())
    }
}

fn read<'a>(numbers: &Numbers<'_, 'a>, path: &str) -> BTreeMap<i32, BTreeMap<&'a str, &'a str>> {
    let mut patterns = BTreeMap::new();
    for key in numbers.locale.entries(path).keys() {
        let entries = numbers.locale.entries(&format!("{path}/{key}"));
        let of_category = entries.into_iter().filter_map(|(category, text)| Some((category, text.as_str()?))).collect();
        patterns.insert(i32::try_from(key.len()).unwrap_or(1) - 1, of_category);
    }
    patterns
}
