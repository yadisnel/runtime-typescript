//! Lists, relative times and names.

use rt_cldr::{BUNDLES, Bundles};
use rt_std_lang::intl::list::{ListFormat, ListPart, ListType, Width};
use rt_std_lang::intl::names::{DisplayNames, Named};
use rt_std_lang::intl::number::PartKind;
use rt_std_lang::intl::relative::{RelativeTimeFormat, TimeUnit};

const UNITS: [TimeUnit; 8] = [
    TimeUnit::Second,
    TimeUnit::Minute,
    TimeUnit::Hour,
    TimeUnit::Day,
    TimeUnit::Week,
    TimeUnit::Month,
    TimeUnit::Quarter,
    TimeUnit::Year,
];

fn width(name: &str) -> Width {
    match name {
        "long" => Width::Long,
        "short" => Width::Short,
        _ => Width::Narrow,
    }
}

fn same(wrong: &[String]) {
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_lists_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("lists.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let of = match all[1] {
            "conjunction" => ListType::Conjunction,
            "disjunction" => ListType::Disjunction,
            _ => ListType::Unit,
        };
        let format = ListFormat::new(&bundles, &all[0].replace('-', "_"), of, width(all[2]));
        let texts: Vec<&str> = all[3].split(',').collect();
        let parts = format.parts(&texts).into_iter().map(|part| match part {
            ListPart::Element(at) => format!("element={}", texts[at]),
            ListPart::Literal(text) => format!("literal={text}"),
        });
        let given = parts.collect::<Vec<_>>().join("|");
        if given != all[4] {
            wrong.push(format!("{line}\n    gives {given}"));
        }
    }
    same(&wrong);
    assert_eq!(ListFormat::new(&bundles, "es", ListType::Unit, Width::Long).parts(&[]), []);
}

#[test]
fn the_relative_times_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("relative.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let locale = all[0].replace('-', "_");
        let format = RelativeTimeFormat::new(&bundles, &locale, all[1], width(all[2]), all[3] == "auto");
        let unit = UNITS.into_iter().find(|unit| unit.name() == all[4]).unwrap();
        let parts = format.parts(all[5].parse().unwrap(), unit).into_iter().map(|part| match part.kind {
            PartKind::Literal => format!("literal={}", part.text),
            kind => format!("{}:{}={}", kind.name(), unit.name(), part.text),
        });
        let given = parts.collect::<Vec<_>>().join("|");
        if given != all[6] {
            wrong.push(format!("{line}\n    gives {given}"));
        }
    }
    same(&wrong);
}

#[test]
fn the_names_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("names.tsv").lines() {
        let all: Vec<&str> = line.split('\t').collect();
        let of = match all[1] {
            "language:dialect" => Named::Language { dialects: true },
            "language:standard" => Named::Language { dialects: false },
            "region" => Named::Region,
            "script" => Named::Script,
            "currency" => Named::Currency,
            "calendar" => Named::Calendar,
            _ => Named::DateTimeField,
        };
        let given = DisplayNames::new(&bundles, &all[0].replace('-', "_"), of, width(all[2])).of(all[3], false);
        if given.as_deref().unwrap_or_default() != all[4] {
            wrong.push(format!("{line}\n    gives {given:?}"));
        }
    }
    same(&wrong);
}

#[test]
fn each_variant_has_its_name_and_an_unknown_field_has_none() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let names = |of| DisplayNames::new(&bundles, "en", of, Width::Long);
    let language = names(Named::Language { dialects: true });
    assert_eq!(language.of("sl-biske-rozaj", false).as_deref(), Some("Slovenian (San Giorgio/Bila dialect, Resian)"));
    assert_eq!(language.of("und", false).as_deref(), Some("Unknown language"));
    assert_eq!(names(Named::DateTimeField).of("week", false), None);
    assert_eq!(language.of("en-Qqqq-QQ", true).as_deref(), Some("English (Qqqq, QQ)"));
    assert_eq!(language.of("en-Qqqq-QQ", false), None);
    assert_eq!(names(Named::Region).of("QQ", true).as_deref(), Some("QQ"));
}
