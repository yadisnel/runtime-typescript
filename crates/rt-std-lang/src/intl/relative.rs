//! `Intl.RelativeTimeFormat`: how far a moment is, `dentro de 3 días`.

use rt_cldr::{Bundle, Bundles};

use super::decimal::DigitOptions;
use super::list::Width;
use super::number::{Grouping, Notation, Number, NumberFormat, NumberOptions, Part, PartKind, SignDisplay, Style};
use super::plural::Category;

/// The units of `format`, without the `s` that some callers write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeUnit {
    /// `second`.
    Second,
    /// `minute`.
    Minute,
    /// `hour`.
    Hour,
    /// `day`.
    Day,
    /// `week`.
    Week,
    /// `month`.
    Month,
    /// `quarter`.
    Quarter,
    /// `year`.
    Year,
}

impl TimeUnit {
    /// Every unit, the shortest first.
    pub const ALL: [TimeUnit; 8] = [
        TimeUnit::Second,
        TimeUnit::Minute,
        TimeUnit::Hour,
        TimeUnit::Day,
        TimeUnit::Week,
        TimeUnit::Month,
        TimeUnit::Quarter,
        TimeUnit::Year,
    ];

    /// Its name in CLDR and in the parts.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TimeUnit::Second => "second",
            TimeUnit::Minute => "minute",
            TimeUnit::Hour => "hour",
            TimeUnit::Day => "day",
            TimeUnit::Week => "week",
            TimeUnit::Month => "month",
            TimeUnit::Quarter => "quarter",
            TimeUnit::Year => "year",
        }
    }
}

/// A formatter of relative times for a locale.
#[derive(Clone, Debug)]
pub struct RelativeTimeFormat<'a> {
    texts: Bundle<'a>,
    numbers: NumberFormat<'a>,
    width: Width,
    /// `numeric: "auto"`: `yesterday` for one day ago.
    words: bool,
}

impl<'a> RelativeTimeFormat<'a> {
    /// The formatter of a locale written as CLDR does, with the numbering system `numbering`.
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, numbering: &str, width: Width, words: bool) -> Self {
        let options = NumberOptions {
            numbering,
            style: Style::Decimal,
            notation: Notation::Standard,
            digits: DigitOptions::default(),
            grouping: Grouping::Auto,
            sign: SignDisplay::Never,
        };
        let numbers = NumberFormat::new(bundles, locale, &options);
        RelativeTimeFormat { texts: bundles.open("locales", locale), numbers, width, words }
    }

    /// The parts of `value` units from now, a finite number. The parts of the number are those that are not literals.
    #[must_use]
    pub fn parts(&self, value: f64, unit: TimeUnit) -> Vec<Part> {
        let path = |rest: &str| format!("fields/{}{}/{rest}", unit.name(), self.width.suffix());
        let literal = |text: &str| Part { kind: PartKind::Literal, text: text.to_owned() };
        if self.words && [-2.0, -1.0, 0.0, 1.0, 2.0].contains(&value) {
            // `-0` is read as 0 here, and as the past below.
            if let Some(word) = self.texts.str(&path(&format!("relative/{}", value + 0.0))) {
                return vec![literal(word)];
            }
        }
        let direction = if value.is_sign_negative() { "past" } else { "future" };
        let (number, category) = self.numbers.parts_and_category(&Number::from(value));
        let form = |category: Category| self.texts.str(&path(&format!("relativeTime/{direction}/{}", category.name())));
        let pattern = form(category).or_else(|| form(Category::Other)).unwrap_or("{0}");
        let (before, after) = pattern.split_once("{0}").unwrap_or((pattern, ""));
        let number = if pattern.contains("{0}") { number } else { Vec::new() };
        let all = std::iter::once(literal(before)).chain(number).chain(std::iter::once(literal(after)));
        all.filter(|part| !part.text.is_empty()).collect()
    }
}
