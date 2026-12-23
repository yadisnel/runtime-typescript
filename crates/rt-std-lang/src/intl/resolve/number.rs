//! The options of `Intl.NumberFormat`.

use rt_cldr::Bundles;

use super::digits::{Digits, digit_options};
use super::locale::{Found, LATIN, Locales, bundle_of, numbering};
use super::{InvalidOptions, Options, meant, names};
use crate::intl::number::{
    CurrencyDisplay, Grouping, Notation, NumberFormat, NumberOptions, SignDisplay, Style, UnitDisplay,
};

/// `style`.
const DECIMAL: &str = "decimal";
const PERCENT: &str = "percent";
const CURRENCY: &str = "currency";
const UNIT: &str = "unit";
/// `notation`.
const STANDARD: &str = "standard";
const SCIENTIFIC: &str = "scientific";
const ENGINEERING: &str = "engineering";
const COMPACT: &str = "compact";
/// `useGrouping` and `signDisplay`.
const AUTO: &str = "auto";
const ALWAYS: &str = "always";
const MIN2: &str = "min2";
const FALSE: &str = "false";
const TRUE: &str = "true";
/// The booleans of a program, that are not the texts with their names.
const IS_TRUE: &str = "!true";
const IS_FALSE: &str = "!false";
/// How long names are.
const SHORT: &str = "short";
const NARROW: &str = "narrow";
const LONG: &str = "long";
/// `currencySign`.
const ACCOUNTING: &str = "accounting";

const CURRENCY_DISPLAYS: [(&str, CurrencyDisplay); 4] = [
    ("symbol", CurrencyDisplay::Symbol),
    ("narrowSymbol", CurrencyDisplay::NarrowSymbol),
    ("code", CurrencyDisplay::Code),
    ("name", CurrencyDisplay::Name),
];
const UNIT_DISPLAYS: [(&str, UnitDisplay); 3] =
    [(SHORT, UnitDisplay::Short), (NARROW, UnitDisplay::Narrow), (LONG, UnitDisplay::Long)];
const SIGNS: [(&str, SignDisplay); 5] = [
    (AUTO, SignDisplay::Auto),
    ("never", SignDisplay::Never),
    (ALWAYS, SignDisplay::Always),
    ("exceptZero", SignDisplay::ExceptZero),
    ("negative", SignDisplay::Negative),
];
const GROUPINGS: [(&str, Grouping); 4] =
    [(AUTO, Grouping::Auto), (FALSE, Grouping::Never), (ALWAYS, Grouping::Always), (MIN2, Grouping::Min2)];

/// The most digits after the point of a number that says nothing about them.
const USUAL_FRACTION: u16 = 3;
/// Those of a currency without its own.
const USUAL_CURRENCY_DIGITS: u16 = 2;

/// The units that ECMA-402 takes, alone or in pairs with `-per-`.
pub(in crate::intl) const UNITS: [&str; 45] = [
    "acre",
    "bit",
    "byte",
    "celsius",
    "centimeter",
    "day",
    "degree",
    "fahrenheit",
    "fluid-ounce",
    "foot",
    "gallon",
    "gigabit",
    "gigabyte",
    "gram",
    "hectare",
    "hour",
    "inch",
    "kilobit",
    "kilobyte",
    "kilogram",
    "kilometer",
    "liter",
    "megabit",
    "megabyte",
    "meter",
    "microsecond",
    "mile",
    "mile-scandinavian",
    "milliliter",
    "millimeter",
    "millisecond",
    "minute",
    "month",
    "nanosecond",
    "ounce",
    "percent",
    "petabyte",
    "pound",
    "second",
    "stone",
    "terabit",
    "terabyte",
    "week",
    "yard",
    "year",
];

fn is_unit(unit: &str) -> bool {
    UNITS.contains(&unit)
        || unit.split_once("-per-").is_some_and(|(unit, per)| UNITS.contains(&unit) && UNITS.contains(&per))
}

/// How many digits after the point a currency has.
fn currency_digits(bundles: &Bundles<'_>, code: &str) -> u16 {
    let currencies = bundles.without_locale("curr").and_then(|table| table.get("CurrencyMeta")?.as_table());
    let digits = |code: &str| currencies?.get(code)?.as_ints()?.iter().next();
    let digits = digits(code).or_else(|| digits("DEFAULT"));
    digits.and_then(|digits| u16::try_from(digits).ok()).unwrap_or(USUAL_CURRENCY_DIGITS)
}

/// The options of the style.
#[derive(Default)]
struct StyleOptions {
    style: &'static str,
    currency: Option<String>,
    currency_display: Option<&'static str>,
    currency_sign: Option<&'static str>,
    unit: Option<String>,
    unit_display: Option<&'static str>,
}

impl StyleOptions {
    fn new(asked: &Options) -> Result<StyleOptions, InvalidOptions> {
        let style = asked.one_or_first("style", &[DECIMAL, PERCENT, CURRENCY, UNIT])?;
        let missing = |what: &str| InvalidOptions::Type(format!("{what} is required with {style} style."));
        let currency = asked.get("currency");
        match currency {
            Some(code) if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_alphabetic()) => {
                return Err(InvalidOptions::Range(format!("Invalid currency code : {code}")));
            }
            None if style == CURRENCY => return Err(missing("Currency code")),
            _ => {}
        }
        let currency_display = asked.one_or_first("currencyDisplay", &names(&CURRENCY_DISPLAYS))?;
        let currency_sign = asked.one_or_first("currencySign", &[STANDARD, ACCOUNTING])?;
        let unit = asked.get("unit");
        match unit {
            Some(unit) if !is_unit(unit) => {
                return Err(InvalidOptions::Range(format!("Invalid unit argument for Intl.NumberFormat() '{unit}'")));
            }
            None if style == UNIT => return Err(missing("Unit")),
            _ => {}
        }
        let unit_display = asked.one_or_first("unitDisplay", &names(&UNIT_DISPLAYS))?;
        let mut resolved = StyleOptions { style, ..StyleOptions::default() };
        if style == CURRENCY {
            resolved.currency = currency.map(str::to_ascii_uppercase);
            (resolved.currency_display, resolved.currency_sign) = (Some(currency_display), Some(currency_sign));
        }
        if style == UNIT {
            (resolved.unit, resolved.unit_display) = (unit.map(str::to_owned), Some(unit_display));
        }
        Ok(resolved)
    }

    /// The least and the most digits after the point.
    fn digits(&self, bundles: &Bundles<'_>, notation: &str) -> (u16, u16) {
        match &self.currency {
            Some(code) if notation == STANDARD => {
                let digits = currency_digits(bundles, code);
                (digits, digits)
            }
            _ if self.style == PERCENT => (0, 0),
            _ => (0, USUAL_FRACTION),
        }
    }

    fn put(self, resolved: &mut Options) {
        resolved.put("style", self.style);
        resolved.put_some("currency", self.currency);
        resolved.put_some("currencyDisplay", self.currency_display);
        resolved.put_some("currencySign", self.currency_sign);
        resolved.put_some("unit", self.unit);
        resolved.put_some("unitDisplay", self.unit_display);
    }
}

/// `useGrouping`: a boolean or a name.
fn grouping(asked: &Options, is_compact: bool) -> Result<&'static str, InvalidOptions> {
    match asked.get("useGrouping") {
        None | Some(TRUE | FALSE) => Ok(if is_compact { MIN2 } else { AUTO }),
        Some(IS_TRUE) => Ok(ALWAYS),
        Some(IS_FALSE | "") => Ok(FALSE),
        Some(_) => asked.one_or_first("useGrouping", &[MIN2, AUTO, ALWAYS]),
    }
}

/// The options of a formatter of numbers, completed.
///
/// # Errors
///
/// When an option has a value that it does not take, or misses another one.
pub fn number_options(
    bundles: &Bundles<'_>,
    locales: &Locales<'_>,
    asked: &Options,
) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut found = Found::new(bundles, locales);
    let system = numbering(bundles, &mut found, asked.type_name("numberingSystem")?);
    let style = StyleOptions::new(asked)?;
    let notation = asked.one_or_first("notation", &[STANDARD, SCIENTIFIC, ENGINEERING, COMPACT])?;
    let is_compact = notation == COMPACT;
    let digits = Digits::new(asked, style.digits(bundles, notation), is_compact)?;
    let compact = asked.one_or_first("compactDisplay", &[SHORT, LONG])?;
    let grouping = grouping(asked, is_compact)?;
    let sign = asked.one_or_first("signDisplay", &names(&SIGNS))?;
    let mut resolved = Options::default();
    resolved.put("locale", found.tag());
    resolved.put("numberingSystem", system);
    style.put(&mut resolved);
    digits.put_counts(&mut resolved);
    resolved.put("useGrouping", grouping);
    resolved.put("notation", notation);
    resolved.put_some("compactDisplay", is_compact.then_some(compact));
    resolved.put("signDisplay", sign);
    digits.put_rounding(&mut resolved);
    Ok(resolved)
}

/// The formatter of numbers with the options that [`number_options`] resolved.
#[must_use]
pub fn number_format<'a>(bundles: &Bundles<'a>, options: &Options) -> NumberFormat<'a> {
    let style = match options.get("style") {
        Some(PERCENT) => Style::Percent,
        Some(CURRENCY) => Style::Currency {
            code: options.get("currency").unwrap_or_default(),
            display: meant(&CURRENCY_DISPLAYS, options, "currencyDisplay").unwrap_or(CurrencyDisplay::Symbol),
            accounting: options.get("currencySign") == Some(ACCOUNTING),
        },
        Some(UNIT) => Style::Unit {
            unit: options.get("unit").unwrap_or_default(),
            display: meant(&UNIT_DISPLAYS, options, "unitDisplay").unwrap_or(UnitDisplay::Short),
        },
        _ => Style::Decimal,
    };
    let own = NumberOptions {
        numbering: options.get("numberingSystem").unwrap_or(LATIN),
        style,
        notation: match options.get("notation") {
            Some(SCIENTIFIC) => Notation::Scientific,
            Some(ENGINEERING) => Notation::Engineering,
            Some(COMPACT) => Notation::Compact { long: options.get("compactDisplay") == Some(LONG) },
            _ => Notation::Standard,
        },
        digits: digit_options(options),
        grouping: meant(&GROUPINGS, options, "useGrouping").unwrap_or(Grouping::Auto),
        sign: meant(&SIGNS, options, "signDisplay").unwrap_or(SignDisplay::Auto),
    };
    NumberFormat::new(bundles, &bundle_of(options.get("locale").unwrap_or_default()), &own)
}
