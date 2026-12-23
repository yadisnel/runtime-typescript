//! `Intl.NumberFormat`: a number in the form of a locale, in parts (ECMA-402 `PartitionNumberPattern`, with the rules of
//! ICU where the standard leaves the form to the implementation).

mod affix;
mod compact;
mod range;
pub(in crate::intl) mod symbols;
mod unit;

use rt_cldr::{Bundle, Bundles};

use self::affix::{Affixes, Pattern};
use self::compact::Compact;
use self::symbols::Symbols;
use super::decimal::{Decimal, DigitOptions, Shown};
use super::plural::{Category, Kind, Operands, Plurals};

pub use self::range::{Source, text as range_text};

/// What a part of the text is: `type` of `formatToParts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// What means about the same as the number.
    ApproximatelySign,
    /// `K` of `1K`.
    Compact,
    /// `€`.
    Currency,
    /// The decimal point.
    Decimal,
    /// The sign of the exponent.
    ExponentMinusSign,
    /// The digits of the exponent.
    ExponentInteger,
    /// `E` of `1E3`.
    ExponentSeparator,
    /// The digits after the point.
    Fraction,
    /// The separator of thousands.
    Group,
    /// `∞`.
    Infinity,
    /// Digits before the point.
    Integer,
    /// Spaces, brackets and what no other kind says.
    Literal,
    /// The minus sign.
    MinusSign,
    /// `NaN`.
    Nan,
    /// The plus sign.
    PlusSign,
    /// `%`.
    PercentSign,
    /// `km`.
    Unit,
}

impl PartKind {
    /// Its name in ECMA-402.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PartKind::ApproximatelySign => "approximatelySign",
            PartKind::Compact => "compact",
            PartKind::Currency => "currency",
            PartKind::Decimal => "decimal",
            PartKind::ExponentMinusSign => "exponentMinusSign",
            PartKind::ExponentInteger => "exponentInteger",
            PartKind::ExponentSeparator => "exponentSeparator",
            PartKind::Fraction => "fraction",
            PartKind::Group => "group",
            PartKind::Infinity => "infinity",
            PartKind::Integer => "integer",
            PartKind::Literal => "literal",
            PartKind::MinusSign => "minusSign",
            PartKind::Nan => "nan",
            PartKind::PlusSign => "plusSign",
            PartKind::PercentSign => "percentSign",
            PartKind::Unit => "unit",
        }
    }
}

/// A part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// What it is.
    pub kind: PartKind,
    /// Its text.
    pub text: String,
}

impl Part {
    fn new(kind: PartKind, text: impl Into<String>) -> Part {
        Part { kind, text: text.into() }
    }
}

/// The text of some parts.
#[must_use]
pub fn joined(parts: &[Part]) -> String {
    parts.iter().map(|part| part.text.as_str()).collect()
}

/// `currencyDisplay`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrencyDisplay {
    /// `US$`.
    Symbol,
    /// `$`.
    NarrowSymbol,
    /// `USD`.
    Code,
    /// `US dollars`.
    Name,
}

/// `unitDisplay`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitDisplay {
    /// `16 l`.
    Short,
    /// `16l`.
    Narrow,
    /// `16 litres`.
    Long,
}

/// `style`, with its own options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style<'o> {
    /// A number.
    Decimal,
    /// A number of hundredths.
    Percent,
    /// An amount of money.
    Currency {
        /// The code of ISO 4217, in capitals.
        code: &'o str,
        /// How the currency is written.
        display: CurrencyDisplay,
        /// `currencySign: "accounting"`: brackets for what is negative, where the locale has them.
        accounting: bool,
    },
    /// A measure.
    Unit {
        /// A unit of ECMA-402, `kilometer-per-hour`.
        unit: &'o str,
        /// How the unit is written.
        display: UnitDisplay,
    },
}

/// `notation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    /// Every digit.
    Standard,
    /// `1.2E3`.
    Scientific,
    /// The same, with exponents that 3 divides.
    Engineering,
    /// `1.2K`.
    Compact {
        /// `compactDisplay: "long"`: `1.2 thousand`.
        long: bool,
    },
}

/// `useGrouping`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    /// No separators.
    Never,
    /// Those that the locale has; those of `Min2` in a compact number.
    Auto,
    /// The separators from four digits on.
    Always,
    /// The separators when the first group has two digits.
    Min2,
}

/// `signDisplay`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignDisplay {
    /// Of negative numbers, `-0` too.
    Auto,
    /// Of every number.
    Always,
    /// Of none.
    Never,
    /// Of every number that is not shown as zero.
    ExceptZero,
    /// Of negative numbers that are not shown as zero.
    Negative,
}

/// The options of a formatter, already resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberOptions<'o> {
    /// The numbering system: `latn`.
    pub numbering: &'o str,
    /// `style`.
    pub style: Style<'o>,
    /// `notation`.
    pub notation: Notation,
    /// The digits that are shown.
    pub digits: DigitOptions,
    /// `useGrouping`.
    pub grouping: Grouping,
    /// `signDisplay`.
    pub sign: SignDisplay,
}

/// A value to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Number {
    /// `NaN`.
    Nan,
    /// An infinity.
    Infinity {
        /// Whether it is the negative one.
        negative: bool,
    },
    /// Any other number.
    Finite(Decimal),
}

impl From<f64> for Number {
    fn from(value: f64) -> Number {
        match Decimal::from_f64(value) {
            Some(decimal) => Number::Finite(decimal),
            None if value.is_nan() => Number::Nan,
            None => Number::Infinity { negative: value < 0.0 },
        }
    }
}

/// The sign that is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    None,
    Minus,
    Plus,
}

/// What goes before and after something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Around {
    before: Vec<Part>,
    after: Vec<Part>,
}

impl Around {
    /// How many code points it adds.
    fn len(&self) -> usize {
        self.before.iter().chain(&self.after).map(|part| part.text.chars().count()).sum()
    }

    fn wrap(&self, inside: Vec<Part>) -> Vec<Part> {
        self.before.iter().cloned().chain(inside).chain(self.after.iter().cloned()).collect()
    }
}

/// A number in its layers, from the inside to the outside.
struct Layers {
    /// The digits, with their exponent.
    digits: Vec<Part>,
    /// The sign, the symbol of the currency, the percent sign and the suffix of a compact number.
    affixes: Around,
    /// The unit, or the name of the currency.
    unit: Around,
    category: Category,
    sign: Sign,
}

/// A formatter of numbers for a locale.
#[derive(Clone, Debug)]
pub struct NumberFormat<'a> {
    symbols: Symbols<'a>,
    plurals: Plurals<'a>,
    pattern: Pattern,
    affixes: Affixes,
    compact: Option<Compact<'a>>,
    unit: Option<unit::Names>,
    percent: bool,
    scientific: Option<i32>,
    digits: DigitOptions,
    /// The digits that the first group needs; `None` without separators.
    first_group: Option<usize>,
    sign: SignDisplay,
    range: String,
}

impl<'a> NumberFormat<'a> {
    /// The formatter of a locale written as CLDR does (`es_MX`).
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, options: &NumberOptions<'_>) -> NumberFormat<'a> {
        let locales = bundles.open("locales", locale);
        let numbers = Numbers { locale: &locales, numbering: options.numbering };
        let pattern = Pattern::parse(numbers.get(pattern_name(options)).unwrap_or("#,##0.###"));
        NumberFormat {
            symbols: Symbols::new(bundles, &numbers),
            plurals: Plurals::new(bundles, locale, Kind::Cardinal),
            affixes: Affixes::new(bundles, locale, options),
            compact: Compact::new(&numbers, options),
            unit: unit::Names::new(bundles, locale, options),
            percent: options.style == Style::Percent,
            scientific: match options.notation {
                Notation::Scientific => Some(1),
                Notation::Engineering => Some(3),
                _ => None,
            },
            digits: options.digits,
            first_group: first_group(&locales, options),
            sign: options.sign,
            range: numbers.get("miscPatterns/range").unwrap_or("{0}–{1}").to_owned(),
            pattern,
        }
    }

    /// The parts of a number.
    #[must_use]
    pub fn parts(&self, value: &Number) -> Vec<Part> {
        self.written(self.layers(value, false))
    }

    /// The parts of a number and the plural category of what it counts.
    #[must_use]
    pub fn parts_and_category(&self, value: &Number) -> (Vec<Part>, Category) {
        let layers = self.layers(value, false);
        let category = layers.category;
        (self.written(layers), category)
    }

    fn written(&self, layers: Layers) -> Vec<Part> {
        let Layers { digits, affixes, unit, category, .. } = layers;
        let says_number = self.unit.as_ref().is_some_and(|names| names.says_number(category));
        let inside = if says_number { Vec::new() } else { self.affixes.wrap(&affixes, digits) };
        merged(unit.wrap(inside))
    }

    fn layers(&self, value: &Number, approximately: bool) -> Layers {
        let (negative, digits, category, compact) = match value {
            Number::Nan => (false, vec![Part::new(PartKind::Nan, self.symbols.nan)], Category::Other, None),
            Number::Infinity { negative } => {
                (*negative, vec![Part::new(PartKind::Infinity, self.symbols.infinity)], Category::Other, None)
            }
            Number::Finite(value) => self.finite(value),
        };
        let is_zero = match value {
            Number::Nan => true,
            Number::Infinity { .. } => false,
            Number::Finite(_) => digits.iter().all(|part| self.symbols.is_zero(part)),
        };
        let sign = self.sign_of(negative, is_zero);
        let pattern = compact.as_ref().unwrap_or(&self.pattern);
        let digits = if pattern.without_digits { Vec::new() } else { digits };
        Layers {
            affixes: self.affixes.around(pattern, sign, approximately, &self.symbols),
            unit: self.unit.as_ref().map_or_else(Around::default, |unit| unit.around(category)),
            digits,
            category,
            sign,
        }
    }

    fn sign_of(&self, negative: bool, is_zero: bool) -> Sign {
        match self.sign {
            SignDisplay::Never => Sign::None,
            SignDisplay::Auto => {
                if negative {
                    Sign::Minus
                } else {
                    Sign::None
                }
            }
            SignDisplay::Always => {
                if negative {
                    Sign::Minus
                } else {
                    Sign::Plus
                }
            }
            SignDisplay::ExceptZero | SignDisplay::Negative if is_zero => Sign::None,
            _ if negative => Sign::Minus,
            SignDisplay::ExceptZero => Sign::Plus,
            SignDisplay::Negative => Sign::None,
        }
    }

    /// Whether it is negative, its digits, its plural category and the pattern of its power of ten.
    fn finite(&self, value: &Decimal) -> (bool, Vec<Part>, Category, Option<Pattern>) {
        let value = if self.percent { value.scaled(2) } else { value.clone() };
        let (shown, exponent) = self.with_exponent(&value);
        let mut parts = Vec::new();
        self.symbols.write_integer(&shown.integer, self.pattern.groups, self.first_group, &mut parts);
        if !shown.fraction.is_empty() {
            parts.push(Part::new(PartKind::Decimal, self.symbols.decimal));
            parts.push(Part::new(PartKind::Fraction, self.symbols.digits(&shown.fraction)));
        }
        if self.scientific.is_some() {
            self.symbols.write_exponent(exponent, &mut parts);
        }
        let compact = self.compact.as_ref().and_then(|compact| {
            // The suffix goes with the digits that are shown, `1 thousand`.
            let category = self.plurals.category(&Operands::new(&shown, 0));
            compact.pattern(Compact::magnitude(&value, &shown, exponent), category, shown.is_one())
        });
        // ICU chooses the form of a unit before it makes the number compact.
        let operands = match self.compact {
            Some(_) => Operands::new(&value.shown(&self.digits), 0),
            None => Operands::new(&shown.times_power_of_ten(exponent), exponent),
        };
        let category = self.plurals.category(&operands);
        (shown.negative, parts, category, compact)
    }

    /// The digits of a value over the power of ten that its notation takes out of it (`ComputeExponent`).
    fn with_exponent(&self, value: &Decimal) -> (Shown, i32) {
        let magnitude = value.magnitude();
        let first = self.exponent(magnitude);
        let shown = value.scaled(-first).shown(&self.digits);
        if value.is_zero() || shown.is_zero() || digits_of(&shown) - 1 == magnitude - first {
            return (shown, first);
        }
        // Rounding made it one digit longer: 999,999 is 1M and not 1000K.
        let second = self.exponent(magnitude + 1);
        if first == second { (shown, first) } else { (value.scaled(-second).shown(&self.digits), second) }
    }

    fn exponent(&self, magnitude: i32) -> i32 {
        match (self.scientific, &self.compact) {
            (Some(step), _) => magnitude.div_euclid(step) * step,
            (None, Some(compact)) => compact.exponent(magnitude),
            (None, None) => 0,
        }
    }
}

/// The place of the first digit that is not a zero: 3 of `123`, and -1 of `0.012`.
fn digits_of(shown: &Shown) -> i32 {
    let length = |text: &str| i32::try_from(text.len()).unwrap_or(i32::MAX);
    let integer = shown.integer.trim_start_matches('0');
    if integer.is_empty() {
        length(shown.fraction.trim_start_matches('0')) - length(&shown.fraction)
    } else {
        length(integer)
    }
}

/// The symbols of a locale in a numbering system.
pub(in crate::intl) fn symbols_of<'a>(bundles: &Bundles<'a>, locale: &str, numbering: &str) -> Symbols<'a> {
    let locale = bundles.open("locales", locale);
    Symbols::new(bundles, &Numbers { locale: &locale, numbering })
}

/// The data that a locale has for a numbering system; what is missing is that of the Latin digits.
struct Numbers<'b, 'a> {
    locale: &'b Bundle<'a>,
    numbering: &'b str,
}

impl<'a> Numbers<'_, 'a> {
    fn get(&self, path: &str) -> Option<&'a str> {
        let of = |numbering: &str| self.locale.str(&format!("NumberElements/{numbering}/{path}"));
        of(self.numbering).or_else(|| of("latn"))
    }
}

/// The pattern of the style.
fn pattern_name(options: &NumberOptions<'_>) -> &'static str {
    match options.style {
        Style::Currency { display: CurrencyDisplay::Name, .. } => "patterns/decimalFormat",
        Style::Currency { accounting: true, .. } => "patterns/accountingFormat",
        Style::Currency { .. } => "patterns/currencyFormat",
        _ if unit::is_percent_sign(options) => "patterns/percentFormat",
        _ => "patterns/decimalFormat",
    }
}

fn first_group(locale: &Bundle<'_>, options: &NumberOptions<'_>) -> Option<usize> {
    let of_locale =
        || locale.str("NumberElements/minimumGroupingDigits").and_then(|text| text.parse().ok()).unwrap_or(1);
    match options.grouping {
        Grouping::Never => None,
        Grouping::Auto if matches!(options.notation, Notation::Compact { .. }) => Some(of_locale().max(2)),
        Grouping::Auto => Some(of_locale()),
        Grouping::Always => Some(1),
        Grouping::Min2 => Some(of_locale().max(2)),
    }
}

/// The parts with those literals together that follow one another.
fn merged(parts: Vec<Part>) -> Vec<Part> {
    range::merged(parts.into_iter().map(|part| (Source::Shared, part))).into_iter().map(|(_, part)| part).collect()
}
