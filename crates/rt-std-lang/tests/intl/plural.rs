//! The plural category of numbers and of ranges.

use rt_cldr::{BUNDLES, Bundles, Table, Value};
use rt_std_lang::intl::decimal::{Decimal, DigitOptions, Precision, Shown};
use rt_std_lang::intl::plural::{Category, Kind, Operands, Plurals};

const NUMBERS: [f64; 24] = [
    0.0,
    1.0,
    2.0,
    3.0,
    4.0,
    5.0,
    6.0,
    7.0,
    8.0,
    10.0,
    11.0,
    12.0,
    20.0,
    21.0,
    22.0,
    42.0,
    80.0,
    100.0,
    101.0,
    1000.0,
    1_000_000.0,
    0.1,
    1.5,
    2.01,
];
const ENDS: [(f64, f64); 7] =
    [(0.0, 1.0), (1.0, 2.0), (1.0, 3.0), (2.0, 5.0), (0.0, 0.5), (1.0, 1_000_000.0), (3.0, 21.0)];

fn joined(categories: impl IntoIterator<Item = Category>) -> String {
    categories.into_iter().map(Category::name).collect::<Vec<_>>().join(",")
}

#[test]
fn the_categories_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    for line in include_str!("plurals.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let kind = if all[1] == "ordinal" { Kind::Ordinal } else { Kind::Cardinal };
        let plurals = Plurals::new(&bundles, &all[0].replace('-', "_"), kind);
        let of = |number: f64| {
            let shown = Decimal::from_f64(number).unwrap().shown(&DigitOptions::default());
            plurals.category(&Operands::new(&shown, 0))
        };
        let given = [
            joined(plurals.categories()),
            joined(NUMBERS.map(of)),
            joined(ENDS.map(|(start, end)| plurals.of_range(of(start), of(end)))),
        ];
        assert_eq!(given.as_slice(), &all[2..], "{} {}", all[0], all[1]);
    }
}

/// The digits of a sample, and the power of ten of one such as `1.1c6`.
fn sample(text: &str) -> (Shown, i32) {
    let (digits, exponent) = text.split_once('c').unwrap_or((text, "0"));
    let exponent: i32 = exponent.parse().unwrap();
    let written = digits.split_once('.').map_or(0, |(_, fraction)| fraction.len());
    let fraction = u8::try_from(written.saturating_sub(usize::try_from(exponent).unwrap())).unwrap();
    let options = DigitOptions { precision: Precision::Fraction(fraction, 20), ..DigitOptions::default() };
    let value = Decimal::parse(digits).unwrap().scaled(exponent);
    (value.shown(&options), exponent)
}

/// The samples of a rule: the numbers alone and the ends of each span.
fn samples(rule: &str) -> impl Iterator<Item = &str> {
    let lists = rule.split('@').skip(1).filter_map(|list| list.split_once(' '));
    lists.flat_map(|(_, list)| list.split([',', '~'])).map(str::trim).filter(|text| !text.is_empty() && *text != "…")
}

#[test]
fn each_sample_of_cldr_has_its_category() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let table = |name: &str| bundles.supplemental("plurals").unwrap().get(name).and_then(Value::as_table).unwrap();
    let mut seen = 0;
    for (kind, names) in [(Kind::Cardinal, "locales"), (Kind::Ordinal, "locales_ordinals")] {
        for (locale, set) in table(names).iter() {
            let plurals = Plurals::new(&bundles, locale, kind);
            let rules: Table<'_> = table("rules").get(set.as_str().unwrap()).and_then(Value::as_table).unwrap();
            for (category, rule) in rules.iter() {
                for text in samples(rule.as_str().unwrap()) {
                    let (shown, exponent) = sample(text);
                    let given = plurals.category(&Operands::new(&shown, exponent));
                    assert_eq!(given.name(), category, "{text} in {locale}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 5_000, "{seen} samples");
}

#[test]
fn a_locale_without_rules_has_one_category() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let plurals = Plurals::new(&bundles, "tlh", Kind::Cardinal);
    assert_eq!(plurals.categories(), [Category::Other]);
    assert_eq!(plurals.of_range(Category::One, Category::One), Category::Other);
    let one = Decimal::from_f64(1.0).unwrap().shown(&DigitOptions::default());
    assert_eq!(plurals.category(&Operands::new(&one, 0)), Category::Other);
    let regional = Plurals::new(&bundles, "es_MX", Kind::Cardinal);
    assert_eq!(regional.categories(), [Category::One, Category::Many, Category::Other]);
}

/// ICU reads the last 18 digits of the whole part, where these numbers have zeros, and gives `other`.
#[test]
fn a_number_of_more_than_18_digits_follows_the_rule() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let category = |locale, number| {
        let shown = Decimal::from_f64(number).unwrap().shown(&DigitOptions::default());
        Plurals::new(&bundles, locale, Kind::Cardinal).category(&Operands::new(&shown, 0))
    };
    assert_eq!(category("es", 1e21), Category::Many);
    assert_eq!(category("ar", 1e21), Category::Other, "it is not 0, which has the category zero");
}
