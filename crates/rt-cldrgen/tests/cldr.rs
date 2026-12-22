//! The bundles from files in memory: what goes in and what is left out, and files that do not read.

use std::collections::BTreeMap;

use rt_cldr::{Bundles, Value};
use rt_cldrgen::cldr::bundles;

const LIKELY: &str = "common/supplemental/likelySubtags.xml";

fn icu() -> BTreeMap<String, String> {
    let empty = [
        "dayPeriods",
        "keyTypeData",
        "metaZones",
        "metadata",
        "numberingSystems",
        "pluralRanges",
        "plurals",
        "timezoneTypes",
    ];
    let mut icu: BTreeMap<String, String> =
        empty.iter().map(|name| (format!("data/misc/{name}.txt"), format!("{name}{{}}"))).collect();
    let supplemental =
        "s{ idValidity{} parentLocales{ en_001{ \"en_GB\", \"en_IN\" } en_150{\"en_DE\"} } }";
    icu.insert("data/misc/supplementalData.txt".into(), supplemental.into());
    icu.insert(
        "data/locales/root.txt".into(),
        "root{ a{\"1\"} b:alias{\"/LOCALE/a\"} n:int{3} Version{\"9\"} }".into(),
    );
    icu.insert("data/locales/en.txt".into(), "en{ a{\"2\"} l{ \"x\", } }".into());
    icu.insert("data/locales/az_Arab.txt".into(), "az_Arab{ \"%%Parent\"{\"root\"} }".into());
    icu.insert("data/locales/en_.txt".into(), "en_{}".into());
    icu.insert("data/locales/LOCALE_DEPS.json".into(), "{}".into());
    icu
}

fn cldr(text: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(LIKELY.to_owned(), text.to_owned())])
}

#[test]
fn the_bundles_have_what_rt_uses() {
    let likely = cldr("<x>\n\t<likelySubtag from=\"tog\" to=\"tog_Latn_MW\" origin=\"sil1\"/>\n");
    let bytes = bundles(&icu(), &likely).unwrap();
    let all = Bundles::new(&bytes).unwrap();
    assert_eq!(all.locales(), ["az_Arab", "en"]);
    let en = all.open("locales", "en_GB");
    assert_eq!(all.chain("en_GB"), ["en_GB", "en_001", "en", "root"]);
    assert_eq!(all.chain("en_DE")[1], "en_150");
    assert_eq!(all.chain("az_Arab"), ["az_Arab", "root"]);
    assert_eq!((en.str("b"), en.str("l/0"), en.str("Version")), (Some("2"), Some("x"), None));
    assert_eq!(en.get("n").and_then(Value::as_ints).unwrap().iter().next(), Some(3));
    assert_eq!(
        all.supplemental("likelySubtags").unwrap().get("tog"),
        Some(Value::Str("tog_Latn_MW"))
    );
    assert_eq!(all.supplemental("supplementalData").unwrap().get("idValidity"), None);
}

#[test]
fn files_that_do_not_read_are_errors() {
    let good = cldr("");
    let with = |name: &str, text: &str| {
        let mut icu = icu();
        icu.insert(name.to_owned(), text.to_owned());
        bundles(&icu, &good).unwrap_err()
    };
    assert!(with("data/locales/en.txt", "en{").starts_with("data/locales/en.txt: at "));
    assert_eq!(with("data/curr/en.txt", "en{\"x\"}"), "data/curr/en.txt: a table expected");
    assert_eq!(with("data/misc/supplementalData.txt", "s{}"), "supplementalData: no parentLocales");
    assert_eq!(bundles(&BTreeMap::new(), &good).unwrap_err(), "no file data/misc/dayPeriods.txt");
    assert_eq!(bundles(&icu(), &BTreeMap::new()).unwrap_err(), format!("no file {LIKELY}"));
    let bad = cldr("<likelySubtag from=\"aa\"/>");
    assert_eq!(bundles(&icu(), &bad).unwrap_err(), format!("{LIKELY}: a line does not read"));
}
