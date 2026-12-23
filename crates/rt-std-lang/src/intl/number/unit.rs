//! The names of units and of currencies, which go around a number with its sign: `{0} kilómetros`, `{0} euros`.

use std::collections::BTreeMap;

use rt_cldr::{Bundle, Bundles};

use super::{Around, CurrencyDisplay, Notation, NumberOptions, Part, PartKind, Style, UnitDisplay};
use crate::intl::plural::Category;

/// Where the number goes in a pattern.
const NUMBER: &str = "{0}";

/// The pattern of each plural category.
#[derive(Clone, Debug)]
pub(super) struct Names {
    patterns: BTreeMap<String, String>,
    /// The name of the currency in each category; the pattern has it at `{1}`.
    currency: Option<BTreeMap<String, String>>,
}

/// Whether the style is written with the pattern of the percentages.
pub(super) fn is_percent_sign(options: &NumberOptions<'_>) -> bool {
    let compact = matches!(options.notation, Notation::Compact { .. });
    match options.style {
        Style::Percent => !compact,
        Style::Unit { unit: "percent", display } => display != UnitDisplay::Long && !compact,
        _ => false,
    }
}

impl Names {
    pub(super) fn new(bundles: &Bundles<'_>, locale: &str, options: &NumberOptions<'_>) -> Option<Names> {
        if is_percent_sign(options) {
            return None;
        }
        match options.style {
            Style::Currency { code, display: CurrencyDisplay::Name, .. } => {
                Some(of_currency(&bundles.open("curr", locale), code))
            }
            Style::Unit { unit, display } => Some(of_unit(&bundles.open("unit", locale), unit, display)),
            Style::Percent => Some(of_unit(&bundles.open("unit", locale), "percent", UnitDisplay::Short)),
            _ => None,
        }
    }

    /// Whether the form of a category says the number itself: `يوم` is one day.
    pub(super) fn says_number(&self, category: Category) -> bool {
        choose(&self.patterns, category).is_some_and(|pattern| !pattern.contains(NUMBER))
    }

    pub(super) fn around(&self, category: Category) -> Around {
        let pattern = choose(&self.patterns, category).unwrap_or(NUMBER);
        let (before, after) = pattern.split_once(NUMBER).unwrap_or(("", pattern));
        let write = |text: &str| match &self.currency {
            None => spaced(text, PartKind::Unit),
            Some(names) => {
                let name = choose(names, category).unwrap_or_default();
                spaced(&text.replace("{1}", name), PartKind::Currency)
            }
        };
        Around { before: write(before), after: write(after) }
    }
}

fn choose(all: &BTreeMap<String, String>, category: Category) -> Option<&str> {
    all.get(category.name()).or_else(|| all.get(Category::Other.name())).map(String::as_str)
}

/// Whether `c` is a space or a mark of the direction of the text, which are literals at the ends of any other part.
fn is_filler(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// `text` with the spaces and the marks at both ends as literals.
pub(super) fn spaced(text: &str, kind: PartKind) -> Vec<Part> {
    let name = text.trim_matches(is_filler);
    if name.is_empty() {
        return vec![Part::new(PartKind::Literal, text)];
    }
    let start = text.find(name).unwrap_or(0);
    let parts = [(PartKind::Literal, &text[..start]), (kind, name), (PartKind::Literal, &text[start + name.len()..])];
    parts.into_iter().map(|(kind, text)| Part::new(kind, text)).collect()
}

/// The strings of the table at `path`.
fn strings(bundle: &Bundle<'_>, path: &str) -> BTreeMap<String, String> {
    let entries = bundle.entries(path).into_iter();
    entries.filter_map(|(key, value)| Some((key.to_owned(), value.as_str()?.to_owned()))).collect()
}

fn of_currency(names: &Bundle<'_>, code: &str) -> Names {
    let mut currency = strings(names, &format!("CurrencyPlurals/{code}"));
    if !currency.contains_key(Category::Other.name()) {
        let name = names.str(&format!("Currencies/{code}/1")).unwrap_or(code);
        currency.insert(Category::Other.name().to_owned(), name.to_owned());
    }
    Names { patterns: strings(names, "CurrencyUnitPatterns"), currency: Some(currency) }
}

fn of_unit(names: &Bundle<'_>, unit: &str, display: UnitDisplay) -> Names {
    let width = match display {
        UnitDisplay::Short => "unitsShort",
        UnitDisplay::Narrow => "unitsNarrow",
        UnitDisplay::Long => "units",
    };
    let patterns = patterns_of(names, width, unit).or_else(|| compound(names, width, unit)).unwrap_or_default();
    Names { patterns, currency: None }
}

/// The patterns of a unit that CLDR has under some quantity: `units/length/kilometer`.
fn patterns_of(names: &Bundle<'_>, width: &str, unit: &str) -> Option<BTreeMap<String, String>> {
    let quantities = names.entries("units");
    let found = quantities.keys().map(|quantity| strings(names, &format!("{width}/{quantity}/{unit}")));
    found.into_iter().find(|patterns| patterns.contains_key(Category::Other.name()))
}

/// The patterns of `a-per-b`, from those of its two units.
fn compound(names: &Bundle<'_>, width: &str, unit: &str) -> Option<BTreeMap<String, String>> {
    let (numerator, denominator) = unit.split_once("-per-")?;
    let numerator = patterns_of(names, width, numerator)?;
    let denominator = patterns_of(names, width, denominator)?;
    let per = if let Some(per) = denominator.get("per") {
        per.clone()
    } else {
        let one = denominator.get(Category::One.name()).or_else(|| denominator.get(Category::Other.name()))?;
        names.str(&format!("{width}/compound/per"))?.replace("{1}", one.replace(NUMBER, "").trim())
    };
    let categories = numerator.iter().filter(|(category, _)| Category::ALL.iter().any(|of| of.name() == *category));
    Some(categories.map(|(category, pattern)| (category.clone(), per.replace(NUMBER, pattern))).collect())
}
