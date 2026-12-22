//! The tailorings of ICU: every bundle reads, every rule parses, every import points at a collation that exists, and a
//! locale is exact when ICU's valid locale is the requested one.

mod support;

use rt_cldrgen::locales::IcuCollations;
use rt_cldrgen::pinned;
use rt_cldrgen::rules::{Rule, Setting, parse};

fn icu() -> IcuCollations {
    IcuCollations::read(&pinned(&support::repo(), "cldr").unwrap(), "data/coll/").unwrap()
}

/// Locales with a bundle.
const LOCALES: &str = "af am ar as az be bg bn bo bs bs_Cyrl ca chr cs cy da de de_AT dsb dz ee el en \
    en_US en_US_POSIX eo es et fa fa_AF fi fil fo fr fr_CA ga gl gu ha haw he hi hr hsb hu hy id ig is it ja ka \
    kk kl km kn ko kok ky lb lkt ln lo lt lv mk ml mn mr ms mt my nb ne nl nn om or pa pl ps pt ro ru se si sk sl \
    smn sq sr sr_Latn sv sw ta te th to tr ug uk ur vi wae yi yo zh zh_Hant zu";

#[test]
fn every_tailoring_parses_and_its_imports_exist() {
    let icu = icu();
    let accepted = icu.accepted();
    let mut tailorings = 0;
    let mut relations = 0;
    for id in &accepted {
        let r = icu.resolve(id);
        let (_, text) = icu.rules(&r.locale, &r.collation).expect("the rules it resolved to");
        let rules = parse(text).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        for rule in &rules {
            match rule {
                Rule::Setting(Setting::Import { locale, collation }) => {
                    assert!(
                        icu.rules(locale, collation).is_some(),
                        "{id}: [import {locale} {collation}]"
                    );
                }
                Rule::Relation { .. } => relations += 1,
                _ => {}
            }
        }
        tailorings += 1;
    }
    assert_eq!(tailorings, accepted.len());
    assert!(relations > 100_000, "{relations}");
}

#[test]
fn the_exact_locales() {
    let icu = icu();
    let accepted = icu.accepted();
    for base in LOCALES.split_whitespace() {
        assert!(accepted.iter().any(|a| a == base), "{base}");
    }
    for ok in [
        "de@collation=phonebook",
        "zh_Hant@collation=pinyin",
        "en_US_POSIX",
        "fr_CA",
        "de",
        "es@collation=traditional",
    ] {
        assert!(icu.accepts(ok), "{ok}");
        assert!(accepted.iter().any(|a| a == ok), "{ok}");
    }
    assert!(!accepted.iter().any(|a| a == "root" || a.starts_with("root@")));
    assert_eq!(accepted.len(), accepted.iter().collect::<std::collections::BTreeSet<_>>().len());
}

#[test]
fn the_locales_that_fall_back_to_another() {
    let icu = icu();
    for bad in [
        "",
        "garbage",
        "root",
        "ROOT@collation=search",
        "en_",
        "en_US_",
        "en__",
        "_en",
        "_en_US",
        "__en",
        "en__US_POSIX",
        "en_Comp_US_POSIX",
        "xx_US",
        "en_ZZ",
        "en_USX",
        "en_USA",
        "zh_Blah",
        "zh_Blahh",
        "en_US_FOO",
        "en__FOO",
        "en__POSIX",
        "@collation=phonebook",
        "en-US",
        "en_US-POSIX",
        "en_us",
        "en_uS",
        "en_us_posix",
        "zh_HANT",
        "ZH_hant",
        "de@collation",
        "de@collation=phonebook;",
        "de@;collation=phonebook",
        "zh_TW@collation=stroke",
        "en_US@collation=phonebook",
        "es__TRADITIONAL",
        "x_test",
        "I-test",
        "sv@collation=reformed",
        "de@collation=standard",
        "de@collation=Phonebook",
    ] {
        assert!(!icu.accepts(bad), "{bad:?}");
    }
}

#[test]
fn what_each_locale_opens() {
    let icu = icu();
    let r = icu.resolve("de_AT");
    assert_eq!(
        (r.valid.as_str(), r.locale.as_str(), r.collation.as_str()),
        ("de_AT", "root", "standard")
    );
    assert_eq!(icu.resolve("de_AT@collation=phonebook").locale, "de_AT");
    // One by its parent, the other by the name it stands for.
    assert_eq!(icu.resolve("nb").locale, "no");
    let r = icu.resolve("zh_TW");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("zh_Hant_TW", "stroke"));
    let r = icu.resolve("zh_Hant");
    assert_eq!(
        (r.valid.as_str(), r.locale.as_str(), r.collation.as_str()),
        ("zh_Hant", "zh", "stroke")
    );
    let r = icu.resolve("ko@collation=searchjl");
    assert_eq!((r.locale.as_str(), r.collation.as_str()), ("ko", "searchjl"));
    let r = icu.resolve("fr@collation=searchxx");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("fr@collation=search", "search"));
    let r = icu.resolve("en_US@collation=phonebook");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("en_US", "standard"));
    let r = icu.resolve("root");
    assert_eq!((r.valid.as_str(), r.locale.as_str()), ("", "root"));
    let r = icu.resolve("sv@collation=default");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("sv", "standard"));
}
