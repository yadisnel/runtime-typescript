//! The options of `Intl.PluralRules`, `RelativeTimeFormat`, `ListFormat`, `DisplayNames` and `Segmenter`.

use rt_cldr::Bundles;

use super::digits::{Digits, digit_options};
use super::locale::{Found, LATIN, Locales, bundle_of, numbering};
use super::{InvalidOptions, Options, meant, names, out_of_range};
use crate::intl::decimal::{Decimal, DigitOptions};
use crate::intl::list::{ListFormat, ListType, Width};
use crate::intl::names::{DisplayNames, Named};
use crate::intl::plural::{Category, Kind, Operands, Plurals};
use crate::intl::relative::{RelativeTimeFormat, TimeUnit};
use crate::intl::tag::Tag;

const WIDTHS: [(&str, Width); 3] = [("long", Width::Long), ("short", Width::Short), ("narrow", Width::Narrow)];
const LIST_TYPES: [(&str, ListType); 3] =
    [("conjunction", ListType::Conjunction), ("disjunction", ListType::Disjunction), ("unit", ListType::Unit)];
/// `type` of the names. The language is the one with dialects.
const NAMED: [(&str, Named); 6] = [
    (LANGUAGE, Named::Language { dialects: true }),
    ("region", Named::Region),
    ("script", Named::Script),
    ("currency", Named::Currency),
    ("calendar", Named::Calendar),
    ("dateTimeField", Named::DateTimeField),
];
const FIELDS: [&str; 12] = [
    "era",
    "year",
    "quarter",
    "month",
    "weekOfYear",
    "weekday",
    "day",
    "dayPeriod",
    "hour",
    "minute",
    "second",
    "timeZoneName",
];
const LANGUAGE: &str = "language";
const STANDARD: &str = "standard";
const ORDINAL: &str = "ordinal";
const AUTO: &str = "auto";
const CODE: &str = "code";
/// The most digits after the point that count for a category.
const FRACTION: (u16, u16) = (0, 3);

/// The bundles of the locale of resolved options.
fn bundle(options: &Options) -> String {
    bundle_of(options.get("locale").unwrap_or_default())
}

/// The options of the rules of plurals, completed.
///
/// # Errors
///
/// When an option has a value that it does not take.
pub fn plural_options(
    bundles: &Bundles<'_>,
    locales: &Locales<'_>,
    asked: &Options,
) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut resolved = Options::default();
    resolved.put("locale", Found::new(bundles, locales).tag());
    resolved.put("type", asked.one_or_first("type", &["cardinal", ORDINAL])?);
    let digits = Digits::new(asked, FRACTION, false)?;
    digits.put_counts(&mut resolved);
    let categories = plural_rules(bundles, &resolved).plurals.categories();
    resolved.put("pluralCategories", categories.into_iter().map(Category::name).collect::<Vec<_>>().join(","));
    digits.put_rounding(&mut resolved);
    Ok(resolved)
}

/// The rules of plurals of a locale, for the numbers as some options show them.
#[derive(Clone, Debug)]
pub struct PluralRules<'a> {
    plurals: Plurals<'a>,
    digits: DigitOptions,
}

/// The rules with the options that [`plural_options`] resolved.
#[must_use]
pub fn plural_rules<'a>(bundles: &Bundles<'a>, options: &Options) -> PluralRules<'a> {
    let kind = if options.get("type") == Some(ORDINAL) { Kind::Ordinal } else { Kind::Cardinal };
    PluralRules { plurals: Plurals::new(bundles, &bundle(options), kind), digits: digit_options(options) }
}

impl PluralRules<'_> {
    /// The category of a number.
    #[must_use]
    pub fn select(&self, number: f64) -> Category {
        let shown = Decimal::from_f64(number).map(|number| number.shown(&self.digits));
        shown.map_or(Category::Other, |shown| self.plurals.category(&Operands::new(&shown, 0)))
    }

    /// The category of the numbers from `start` to `end`.
    #[must_use]
    pub fn select_range(&self, start: f64, end: f64) -> Category {
        self.plurals.of_range(self.select(start), self.select(end))
    }
}

/// The options of a formatter of relative times, completed.
///
/// # Errors
///
/// When an option has a value that it does not take.
pub fn relative_options(
    bundles: &Bundles<'_>,
    locales: &Locales<'_>,
    asked: &Options,
) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut found = Found::new(bundles, locales);
    let system = numbering(bundles, &mut found, asked.type_name("numberingSystem")?);
    let mut resolved = Options::default();
    resolved.put("locale", found.tag());
    resolved.put("style", asked.one_or_first("style", &names(&WIDTHS))?);
    resolved.put("numeric", asked.one_or_first("numeric", &["always", AUTO])?);
    resolved.put("numberingSystem", system);
    Ok(resolved)
}

/// The formatter with the options that [`relative_options`] resolved.
#[must_use]
pub fn relative_format<'a>(bundles: &Bundles<'a>, options: &Options) -> RelativeTimeFormat<'a> {
    let width = meant(&WIDTHS, options, "style").unwrap_or(Width::Long);
    let system = options.get("numberingSystem").unwrap_or(LATIN);
    RelativeTimeFormat::new(bundles, &bundle(options), system, width, options.get("numeric") == Some(AUTO))
}

/// The options of a formatter of lists, completed.
///
/// # Errors
///
/// When an option has a value that it does not take.
pub fn list_options(bundles: &Bundles<'_>, locales: &Locales<'_>, asked: &Options) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut resolved = Options::default();
    resolved.put("locale", Found::new(bundles, locales).tag());
    resolved.put("type", asked.one_or_first("type", &names(&LIST_TYPES))?);
    resolved.put("style", asked.one_or_first("style", &names(&WIDTHS))?);
    Ok(resolved)
}

/// The formatter with the options that [`list_options`] resolved.
#[must_use]
pub fn list_format(bundles: &Bundles<'_>, options: &Options) -> ListFormat {
    let of = meant(&LIST_TYPES, options, "type").unwrap_or(ListType::Conjunction);
    ListFormat::new(bundles, &bundle(options), of, meant(&WIDTHS, options, "style").unwrap_or(Width::Long))
}

/// The options of the names of codes, completed.
///
/// # Errors
///
/// When an option has a value that it does not take, or there is no `type`.
pub fn name_options(bundles: &Bundles<'_>, locales: &Locales<'_>, asked: &Options) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut resolved = Options::default();
    resolved.put("locale", Found::new(bundles, locales).tag());
    resolved.put("style", asked.one_or_first("style", &names(&WIDTHS))?);
    let Some(of) = asked.one_of("type", &names(&NAMED))? else {
        return Err(InvalidOptions::Type("Intl.DisplayNames needs the option type.".to_owned()));
    };
    resolved.put("type", of);
    resolved.put("fallback", asked.one_or_first("fallback", &[CODE, "none"])?);
    let display = asked.one_or_first("languageDisplay", &["dialect", STANDARD])?;
    resolved.put_some("languageDisplay", (of == LANGUAGE).then_some(display));
    Ok(resolved)
}

/// The names of codes for a locale.
#[derive(Clone, Debug)]
pub struct Names<'a> {
    by_code: DisplayNames<'a>,
    of: Named,
    /// Whether a code without a name is its own.
    codes: bool,
}

/// The names with the options that [`name_options`] resolved.
#[must_use]
pub fn display_names<'a>(bundles: &Bundles<'a>, options: &Options) -> Names<'a> {
    let of = match meant(&NAMED, options, "type") {
        Some(Named::Language { .. }) | None => {
            Named::Language { dialects: options.get("languageDisplay") != Some(STANDARD) }
        }
        Some(of) => of,
    };
    let width = meant(&WIDTHS, options, "style").unwrap_or(Width::Long);
    let names = DisplayNames::new(bundles, &bundle(options), of, width);
    Names { by_code: names, of, codes: options.get("fallback") == Some(CODE) }
}

impl Names<'_> {
    /// The name of `code`.
    ///
    /// # Errors
    ///
    /// When `code` is not one of its type.
    pub fn of(&self, bundles: &Bundles<'_>, code: &str) -> Result<Option<String>, InvalidOptions> {
        let code = canonical_code(bundles, self.of, code).ok_or_else(|| {
            InvalidOptions::Range(format!("Invalid argument to Intl.DisplayNames.prototype.of: {code}"))
        })?;
        Ok(self.by_code.of(&code, self.codes))
    }
}

/// `code` as it is in its canonical form, if it is one of its type.
fn canonical_code(bundles: &Bundles<'_>, of: Named, code: &str) -> Option<String> {
    let has_letters = |count: usize| code.len() == count && code.bytes().all(|b| b.is_ascii_alphabetic());
    match of {
        Named::Language { .. } => {
            // Only the part that says the language: neither extensions nor private parts.
            let is_language = code.split('-').all(|part| part.len() > 1);
            Tag::canonical(bundles, code).filter(|_| is_language).map(|tag| tag.language_tag())
        }
        Named::Region if has_letters(2) => Some(code.to_ascii_uppercase()),
        Named::Region => (code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit())).then(|| code.to_owned()),
        Named::Script => has_letters(4).then(|| code[..1].to_ascii_uppercase() + &code[1..].to_ascii_lowercase()),
        Named::Currency => has_letters(3).then(|| code.to_ascii_uppercase()),
        Named::Calendar => {
            let mut calendar = Options::default();
            calendar.put("calendar", code);
            calendar.type_name("calendar").ok().flatten()
        }
        Named::DateTimeField => FIELDS.contains(&code).then(|| code.to_owned()),
    }
}

/// The options of a segmenter, completed.
///
/// # Errors
///
/// When an option has a value that it does not take.
pub fn segment_options(
    bundles: &Bundles<'_>,
    locales: &Locales<'_>,
    asked: &Options,
) -> Result<Options, InvalidOptions> {
    asked.matcher()?;
    let mut resolved = Options::default();
    resolved.put("locale", Found::new(bundles, locales).tag());
    resolved.put("granularity", asked.one_or_first("granularity", &["grapheme", "word", "sentence"])?);
    Ok(resolved)
}

/// The locales of `locales.asked` that there are texts for, as they were asked for.
///
/// # Errors
///
/// When `localeMatcher` has a value that it does not take.
pub fn supported<'l>(
    bundles: &Bundles<'_>,
    locales: &Locales<'l>,
    asked: &Options,
) -> Result<Vec<&'l Tag>, InvalidOptions> {
    asked.matcher()?;
    Ok(locales.asked.iter().filter(|tag| super::available(bundles, tag).is_some()).collect())
}

/// The unit of a relative time, in singular or plural.
///
/// # Errors
///
/// When there is no such unit.
pub fn time_unit(name: &str) -> Result<TimeUnit, InvalidOptions> {
    let singular = name.strip_suffix('s').unwrap_or(name);
    TimeUnit::ALL.into_iter().find(|unit| unit.name() == singular).ok_or_else(|| out_of_range("unit", name))
}
