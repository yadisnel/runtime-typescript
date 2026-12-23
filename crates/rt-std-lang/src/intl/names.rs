//! `Intl.DisplayNames`: the names of languages, regions, scripts, currencies, calendars and fields of a date.

use rt_cldr::{Bundle, Bundles};

use super::list::Width;

/// `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// A language tag. With `dialects`, `en-US` is `American English` and not `English (United States)`.
    Language {
        /// `languageDisplay: "dialect"`.
        dialects: bool,
    },
    /// `US`, `419`.
    Region,
    /// `Latn`.
    Script,
    /// `EUR`.
    Currency,
    /// `gregory`.
    Calendar,
    /// `weekOfYear`.
    DateTimeField,
}

/// The names for a locale.
#[derive(Clone, Debug)]
pub struct DisplayNames<'a> {
    of: Named,
    width: Width,
    /// The names of the type.
    names: Bundle<'a>,
    /// The names of the regions, for those of a language.
    regions: Bundle<'a>,
}

/// The names that CLDR gives to some calendars.
const CALENDARS: [(&str, &str); 2] = [("gregory", "gregorian"), ("ethioaa", "ethiopic-amete-alem")];

/// The fields of a date and their names in CLDR.
const FIELDS: [(&str, &str); 12] = [
    ("era", "era"),
    ("year", "year"),
    ("quarter", "quarter"),
    ("month", "month"),
    ("weekOfYear", "week"),
    ("weekday", "weekday"),
    ("day", "day"),
    ("dayPeriod", "dayperiod"),
    ("hour", "hour"),
    ("minute", "minute"),
    ("second", "second"),
    ("timeZoneName", "zone"),
];

/// The parts of a language tag without extensions, as in `sl-Latn-IT-nedis`.
#[derive(Default)]
struct Tag<'t> {
    language: &'t str,
    script: Option<&'t str>,
    region: Option<&'t str>,
    variants: Vec<&'t str>,
}

impl<'t> Tag<'t> {
    fn read(text: &'t str) -> Tag<'t> {
        let mut parts = text.split('-');
        let mut tag = Tag { language: parts.next().unwrap_or(text), ..Tag::default() };
        for part in parts {
            let bytes = part.as_bytes();
            match bytes.len() {
                4 if bytes[0].is_ascii_alphabetic() => tag.script = Some(part),
                2 | 3 => tag.region = Some(part),
                _ => tag.variants.push(part),
            }
        }
        tag
    }
}

impl<'a> DisplayNames<'a> {
    /// The names for a locale written as CLDR does.
    #[must_use]
    pub fn new(bundles: &Bundles<'a>, locale: &str, of: Named, width: Width) -> DisplayNames<'a> {
        let category = match of {
            Named::Language { .. } | Named::Script | Named::Calendar => "lang",
            Named::Region => "region",
            Named::Currency => "curr",
            Named::DateTimeField => "locales",
        };
        DisplayNames { of, width, names: bundles.open(category, locale), regions: bundles.open("region", locale) }
    }

    /// The name of `code`, which is valid and written in its canonical form. A code without a name is written as it is
    /// with `codes`, also inside the name of a language; otherwise there is no name.
    #[must_use]
    pub fn of(&self, code: &str, codes: bool) -> Option<String> {
        self.name(code, codes).or_else(|| codes.then(|| code.to_owned()))
    }

    fn name(&self, code: &str, codes: bool) -> Option<String> {
        let renamed =
            |names: &[(&str, &'static str)]| names.iter().find(|(name, _)| *name == code).map(|named| named.1);
        let name = match self.of {
            Named::Language { dialects } => return self.language(&Tag::read(code), dialects, codes),
            Named::Region => self.sized(&self.names, "Countries", code),
            Named::Script => self.sized(&self.names, "Scripts", code),
            Named::Currency => self.names.str(&format!("Currencies/{code}/1")),
            Named::Calendar => {
                let name = renamed(&CALENDARS).unwrap_or(code);
                self.names.str(&format!("Types/calendar/{name}"))
            }
            Named::DateTimeField => self.names.str(&format!("fields/{}{}/dn", renamed(&FIELDS)?, self.width.suffix())),
        };
        name.map(str::to_owned)
    }

    /// The name of `code` in `table`, the short one when it is asked for and there is one.
    fn sized<'b>(&self, names: &Bundle<'b>, table: &str, code: &str) -> Option<&'b str> {
        let short = if self.width == Width::Long { None } else { names.str(&format!("{table}%short/{code}")) };
        short.or_else(|| names.str(&format!("{table}/{code}")))
    }

    fn language(&self, tag: &Tag<'_>, dialects: bool, codes: bool) -> Option<String> {
        let mut rest = [tag.script, tag.region];
        let whole = match rest {
            [Some(script), Some(region)] => Some(format!("{}_{script}_{region}", tag.language)),
            [Some(part), None] | [None, Some(part)] => Some(format!("{}_{part}", tag.language)),
            [None, None] => None,
        };
        let dialect = whole.filter(|_| dialects).and_then(|id| self.sized(&self.names, "Languages", &id));
        if dialect.is_some() {
            rest = [None, None];
        }
        let named = |name: Option<&str>, code: &str| name.or(codes.then_some(code)).map(str::to_owned);
        let name = named(dialect.or_else(|| self.sized(&self.names, "Languages", tag.language)), tag.language)?;
        let [script, region] = rest;
        let mut details = Vec::new();
        if let Some(code) = script {
            details.push(named(self.sized(&self.names, "Scripts", code), code)?);
        }
        if let Some(code) = region {
            details.push(named(self.sized(&self.regions, "Countries", code), code)?);
        }
        for variant in &tag.variants {
            let code = variant.to_ascii_uppercase();
            details.push(named(self.names.str(&format!("Variants/{code}")), &code)?);
        }
        Some(if details.is_empty() { name } else { self.with_details(&name, &details) })
    }

    /// `name` with its details between brackets. The brackets inside a detail become square.
    fn with_details(&self, name: &str, details: &[String]) -> String {
        let text = |key: &str, otherwise: &'static str| {
            self.names.str(&format!("localeDisplayPattern/{key}")).unwrap_or(otherwise)
        };
        let pattern = text("pattern", "{0} ({1})");
        let square = if pattern.contains('（') { ["［", "］"] } else { ["[", "]"] };
        let separator = text("separator", "{0}, {1}").replace("{0}", "").replace("{1}", "");
        let details = details.join(&separator);
        let details = details.replace(['(', '（'], square[0]).replace([')', '）'], square[1]);
        pattern.replace("{0}", name).replace("{1}", &details)
    }
}
