//! The symbols and the digits of a numbering system in a locale.

use rt_cldr::{Bundles, Value};

use super::unit::spaced;
use super::{Numbers, Part, PartKind};

#[derive(Clone, Debug)]
pub(in crate::intl) struct Symbols<'a> {
    pub(in crate::intl) decimal: &'a str,
    group: &'a str,
    pub(super) minus: &'a str,
    pub(super) plus: &'a str,
    pub(super) percent: &'a str,
    pub(super) approximately: &'a str,
    pub(super) nan: &'a str,
    pub(super) infinity: &'a str,
    exponent: &'a str,
    /// The digits from 0 to 9; empty for those of ASCII.
    digits: Vec<char>,
}

impl<'a> Symbols<'a> {
    pub(super) fn new(bundles: &Bundles<'a>, numbers: &Numbers<'_, 'a>) -> Symbols<'a> {
        let symbol = |name: &str, otherwise| numbers.get(&format!("symbols/{name}")).unwrap_or(otherwise);
        Symbols {
            decimal: symbol("decimal", "."),
            group: symbol("group", ","),
            minus: symbol("minusSign", "-"),
            plus: symbol("plusSign", "+"),
            percent: symbol("percentSign", "%"),
            approximately: symbol("approximatelySign", "~"),
            nan: symbol("nan", "NaN"),
            infinity: symbol("infinity", "∞"),
            exponent: symbol("exponential", "E"),
            digits: digits(bundles, numbers.numbering),
        }
    }

    /// `text`, of ASCII digits, in the digits of the numbering system.
    pub(in crate::intl) fn digits(&self, text: &str) -> String {
        if self.digits.is_empty() {
            return text.to_owned();
        }
        text.bytes().filter_map(|digit| self.digits.get(usize::from(digit - b'0'))).collect()
    }

    /// Whether a part of a number is neither a digit from 1 to 9 nor an infinity.
    pub(super) fn is_zero(&self, part: &Part) -> bool {
        let zero = self.digits.first().copied().unwrap_or('0');
        !matches!(part.kind, PartKind::Integer | PartKind::Fraction) || part.text.chars().all(|digit| digit == zero)
    }

    /// The whole part, in groups of the sizes `(first, others)` from the right.
    pub(super) fn write_integer(
        &self,
        digits: &str,
        (first, others): (usize, usize),
        first_group: Option<usize>,
        parts: &mut Vec<Part>,
    ) {
        let grouped = first_group.is_some_and(|least| first > 0 && digits.len() >= first + least);
        let mut ends = Vec::new();
        if grouped {
            let mut at = digits.len() - first;
            while at > 0 {
                ends.push(at);
                at = at.saturating_sub(others);
            }
        }
        let mut start = 0;
        for end in ends.into_iter().rev() {
            parts.push(Part::new(PartKind::Integer, self.digits(&digits[start..end])));
            parts.push(Part::new(PartKind::Group, self.group));
            start = end;
        }
        parts.push(Part::new(PartKind::Integer, self.digits(&digits[start..])));
    }

    pub(super) fn write_exponent(&self, exponent: i32, parts: &mut Vec<Part>) {
        parts.push(Part::new(PartKind::ExponentSeparator, self.exponent));
        if exponent < 0 {
            parts.extend(spaced(self.minus, PartKind::ExponentMinusSign));
        }
        parts.push(Part::new(PartKind::ExponentInteger, self.digits(&exponent.unsigned_abs().to_string())));
    }
}

/// The digits from 0 to 9 of a numbering system; empty for those of ASCII.
pub(in crate::intl) fn digits(bundles: &Bundles<'_>, numbering: &str) -> Vec<char> {
    if numbering == "latn" {
        return Vec::new();
    }
    let all = bundles.supplemental("numberingSystems").and_then(|table| table.get("numberingSystems")?.as_table());
    let digits = all.and_then(|all| all.get(numbering)?.as_table()?.get("desc").and_then(Value::as_str));
    digits.unwrap_or_default().chars().collect()
}
