//! The options that the constructors of `Intl` take and what `resolvedOptions` gives, against Node.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use rt_cldr::{BUNDLES, Bundles, COLLATION_LOCALES, COLLATION_ROOT};
use rt_collation::Collations;
use rt_std_lang::intl::number::{Number, joined};
use rt_std_lang::intl::resolve::{
    InvalidOptions, Locales, Options, Purpose, collation, collator_options, date_format, date_options, date_resolved,
    display_names, list_format, list_options, name_options, number_format, number_options, plural_options,
    plural_rules, relative_format, relative_options, segment_options, time_unit,
};
use rt_std_lang::intl::tag::Tag;

/// The options of `name=value|name=value`.
fn options(text: &str) -> Options {
    let mut options = Options::default();
    for (name, value) in text.split('|').filter_map(|pair| pair.split_once('=')) {
        options.put(name, value);
    }
    options
}

fn tags(bundles: &Bundles<'_>, text: &str) -> Vec<Tag> {
    text.split(' ').map(|tag| Tag::canonical(bundles, tag).unwrap()).collect()
}

fn answer(resolved: &Result<Options, InvalidOptions>) -> String {
    match resolved {
        Ok(resolved) => resolved.to_string().replace('\u{1f}', "=").replace('\u{1e}', "|"),
        Err(InvalidOptions::Range(_)) => "!RangeError|".to_owned(),
        Err(InvalidOptions::Type(_)) => "!TypeError|".to_owned(),
    }
}

#[test]
fn the_options_of_numbers_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("number-options.tsv").lines() {
        let [locales, asked, expected, value, text] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("five fields: {line}")
        };
        let asked_tags = tags(&bundles, locales);
        let resolved = number_options(&bundles, &Locales { asked: &asked_tags, usual: "en-US" }, &options(asked));
        let given = answer(&resolved);
        let shown = resolved.map(|resolved| {
            let format = number_format(&bundles, &Options::parse(&resolved.to_string()));
            joined(&format.parts(&Number::from(value.parse::<f64>().unwrap())))
        });
        if given.strip_suffix('|') != Some(expected) || shown.as_deref().unwrap_or_default() != text {
            wrong.push(format!("{line}\n    gives\t{given}\t{shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_locales_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let of_node: BTreeSet<String> = include_str!("available.txt").lines().map(str::to_owned).collect();
    let own: BTreeSet<String> = bundles.all_names().iter().map(|name| name.replace('_', "-")).collect();
    let canonical = |name: &String| Tag::canonical(&bundles, name).is_some_and(|tag| tag.to_string() == *name);
    let more: Vec<_> = own.difference(&of_node).filter(|name| canonical(name)).collect();
    let less: Vec<_> = of_node.difference(&own).collect();
    // Node has some of the texts of the first ones, not those of numbers, and takes `nb-NO` for `nb`.
    assert_eq!(more, ["lag", "lag-TZ", "lkt", "lkt-US", "mgo", "mgo-CM", "nb-NO", "nb-SJ", "za", "za-CN"]);
    // Kurdish of Iraq has no texts in its script. Node gives those of no language, and here they are those of `ku`.
    assert_eq!(less, ["ku-IQ"]);
}

#[test]
fn the_options_of_dates_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("date-options.tsv").lines() {
        let [locales, purpose, asked, expected, time, text] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("six fields: {line}")
        };
        let purpose = match purpose {
            "all" => Purpose::All,
            "date" => Purpose::Date,
            "time" => Purpose::Time,
            _ => Purpose::Any,
        };
        let asked_tags = tags(&bundles, locales);
        let locales = Locales { asked: &asked_tags, usual: "en-US" };
        let mut shown = String::new();
        let resolved = date_options(&bundles, &locales, &options(asked), purpose, "UTC").map(|resolved| {
            let format = date_format(&bundles, &Options::parse(&resolved.to_string()));
            shown = format.format(time.parse().unwrap());
            date_resolved(&resolved, &format)
        });
        let given = answer(&resolved);
        // The text of a method says nothing about the options.
        let is_same = given.strip_suffix('|') == Some(expected) || (expected.is_empty() && resolved.is_ok());
        if !is_same || shown != text {
            wrong.push(format!("{line}\n    gives\t{given}\t{shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// The resolved options of a constructor and what its formatter says of `value`.
fn of_words(bundles: &Bundles<'_>, name: &str, locales: &Locales<'_>, asked: &Options, value: &str) -> [String; 2] {
    let resolve = match name {
        "PluralRules" => plural_options,
        "RelativeTimeFormat" => relative_options,
        "ListFormat" => list_options,
        "DisplayNames" => name_options,
        _ => segment_options,
    };
    let resolved = resolve(bundles, locales, asked);
    let given = answer(&resolved);
    let Ok(resolved) = resolved.map(|resolved| Options::parse(&resolved.to_string())) else {
        return [given, String::new()];
    };
    let shown = match name {
        "PluralRules" => {
            let (start, end) = value.split_once(' ').unwrap();
            let rules = plural_rules(bundles, &resolved);
            let [start, end] = [start, end].map(|end| end.parse::<f64>().unwrap());
            format!("{} {}", rules.select(start).name(), rules.select_range(start, end).name())
        }
        "RelativeTimeFormat" => {
            let (number, unit) = value.split_once(' ').unwrap();
            let format = relative_format(bundles, &resolved);
            match time_unit(unit) {
                Ok(unit) => joined(&format.parts(number.parse().unwrap(), unit)),
                Err(_) => "!RangeError".to_owned(),
            }
        }
        "ListFormat" => list_format(bundles, &resolved).format(&value.split(' ').collect::<Vec<_>>()),
        "DisplayNames" => match display_names(bundles, &resolved).of(bundles, value) {
            Ok(name) => name.unwrap_or_else(|| "undefined".to_owned()),
            Err(_) => "!RangeError".to_owned(),
        },
        _ => String::new(),
    };
    [given, shown]
}

#[test]
fn the_options_of_the_other_constructors_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("word-options.tsv").lines() {
        let [name, locales, asked, expected, value, text] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("six fields: {line}")
        };
        let asked_tags = tags(&bundles, locales);
        let locales = Locales { asked: &asked_tags, usual: "en-US" };
        let [given, shown] = of_words(&bundles, name, &locales, &options(asked), value);
        if given.strip_suffix('|') != Some(expected) || shown != text {
            wrong.push(format!("{line}\n    gives\t{given}\t{shown:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_name_of_a_code_does_not_depend_on_its_case() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let name = |of: &str, code: &str| {
        let asked = options(&format!("type={of}"));
        let resolved = name_options(&bundles, &Locales { asked: &[], usual: "es" }, &asked).unwrap();
        display_names(&bundles, &resolved).of(&bundles, code).unwrap().unwrap()
    };
    // Node gives the code back for these ones, and ECMA-402 puts them in their canonical form first.
    assert_eq!(name("region", "es"), "España");
    assert_eq!(name("script", "LATN"), "latino");
    assert_eq!(name("calendar", "ISO8601"), name("calendar", "iso8601"));
}

#[test]
fn the_options_of_comparisons_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let collations = Collations::from_bytes(COLLATION_ROOT, COLLATION_LOCALES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("collator-options.tsv").lines() {
        let [locales, asked, expected, sorted] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("four fields: {line}")
        };
        let asked_tags = tags(&bundles, locales);
        let locales = Locales { asked: &asked_tags, usual: "en-US" };
        let resolved = collator_options(&bundles, &collations, &locales, &options(asked));
        let given = answer(&resolved);
        let signs = resolved.map(|resolved| {
            let own = collation(&collations, &Options::parse(&resolved.to_string()));
            let texts: Vec<&str> = sorted.split(['<', '=', '>']).collect();
            let compared = texts.windows(2).map(|two| match collations.compare(&own, two[0], two[1]) {
                Ordering::Less => '<',
                Ordering::Equal => '=',
                Ordering::Greater => '>',
            });
            compared.collect::<String>()
        });
        let expected_signs: String = sorted.chars().filter(|c| matches!(c, '<' | '=' | '>')).collect();
        if given.strip_suffix('|') != Some(expected) || signs.as_deref().unwrap_or_default() != expected_signs {
            wrong.push(format!("{line}\n    gives\t{given}\t{signs:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}
