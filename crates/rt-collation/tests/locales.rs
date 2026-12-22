//! Collations by locale: each ID opens its tailoring or the one it falls back to, and a few tailorings sort as their
//! languages do.

mod support;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use rt_collation::{
    Alternate, BundleInfo, CaseFirst, Ce, Collation, Collations, LocaleModel, LocaleTables,
    MaxVariable, Settings, Strength, TailoringData,
};
use support::collations;

fn sorted(locale: &str, words: &[&str]) -> Vec<String> {
    let all = collations();
    let c = all.collation(locale);
    let mut w: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
    w.sort_by(|a, b| all.compare(&c, a, b));
    w
}

#[test]
fn tailorings_sort_as_their_languages() {
    assert_eq!(sorted("sv", &["ö", "z", "o", "å", "ä"]), ["o", "z", "å", "ä", "ö"]);
    assert_eq!(sorted("es", &["o", "ñ", "n"]), ["n", "ñ", "o"]);
    assert_eq!(sorted("es@collation=traditional", &["cz", "ch", "d"]), ["cz", "ch", "d"]);
    assert_eq!(sorted("es", &["cz", "ch", "d"]), ["ch", "cz", "d"]);
    let all = collations();
    let de = all.collation("de@collation=phonebook");
    assert_eq!(all.compare(&de, "ä", "ae"), Ordering::Greater);
    assert_eq!(
        all.compare(&Collation { strength: Strength::Primary, ..de }, "ä", "ae"),
        Ordering::Equal
    );
    // English uses the root collation itself.
    let en = all.collation("en");
    assert_eq!((en, all.settings(&en)), (Collation::default(), None));
}

#[test]
fn settings_of_a_tailoring_apply() {
    // Thai shifts punctuation and reorders its script first.
    let all = collations();
    let th = all.collation("th");
    let set = |id: &str| all.settings(&all.collation(id)).cloned().expect("a tailoring");
    assert_eq!(th.alternate, Alternate::Shifted);
    assert_eq!(set("th").reorder.as_deref(), Some(&["Thai".to_owned()][..]));
    // Danish puts uppercase first; Canadian French reads accents backwards.
    assert_eq!(set("da").case_first, Some(CaseFirst::Upper));
    assert!(set("fr_CA").backwards);
}

#[test]
fn a_locale_without_a_tailoring_opens_what_it_falls_back_to() {
    let all = collations();
    for (requested, opened) in [
        ("", "root"),
        ("sv_SE", "sv"),
        ("en_US@collation=phonebook", "en"),
        ("de_CH@collation=phonebook", "de@collation=phonebook"),
        ("nb", "no"),
        ("zh_TW", "zh_Hant"),
        ("zh_HK", "zh_Hant_HK"),
        ("zh_TW@collation=pinyin", "zh@collation=pinyin"),
        ("xx_YY", "root"),
    ] {
        assert_eq!(all.collation(requested), all.collation(opened), "{requested:?}");
    }
    let named = |id: &str| all.collation(id).tailoring.is_some();
    assert!(named("sv") && named("zh_Hant") && !named("root") && !named("en"));
    assert!(!all.model().accepted().iter().any(|id| id.contains("private-")));
}

fn sample() -> LocaleTables {
    let mut bundles = BTreeMap::new();
    let root = BundleInfo {
        has_collations: true,
        default: Some("standard".into()),
        types: vec!["standard".into(), "x".into()],
        ..BundleInfo::default()
    };
    bundles.insert("root".to_owned(), root);
    bundles.insert(
        "aa".to_owned(),
        BundleInfo { parent: Some("root".into()), ..BundleInfo::default() },
    );
    bundles
        .insert("bb".to_owned(), BundleInfo { alias: Some("aa".into()), ..BundleInfo::default() });
    let settings = Settings {
        strength: Some(Strength::Quaternary),
        alternate: Some(Alternate::Shifted),
        max_variable: Some(MaxVariable::Currency),
        case_first: Some(CaseFirst::Lower),
        case_level: Some(false),
        normalization: Some(true),
        numeric_ordering: Some(true),
        backwards: true,
        reorder: Some(vec!["Grek".into()]),
    };
    let ce = Ce { primary: 0x2900_0000, secondary: 0x0500, tertiary: 0x0500 };
    let data = TailoringData {
        settings,
        mappings: vec![(vec![0x61], vec![0x62], vec![ce])],
        suppressed: vec![(0x63, 0x64)],
    };
    let empty = TailoringData {
        settings: Settings { reorder: Some(Vec::new()), ..Settings::default() },
        ..TailoringData::default()
    };
    LocaleTables {
        bundles,
        tailorings: vec![("root".into(), "x".into(), data), ("aa".into(), "y".into(), empty)],
    }
}

#[test]
fn locale_tables_go_and_come_back() {
    let t = sample();
    let bytes = t.to_bytes();
    assert_eq!(LocaleTables::from_bytes(&bytes).unwrap(), t);
    assert!(t.model().unwrap().accepts("aa@collation=x"));
    for strength in
        [Strength::Primary, Strength::Secondary, Strength::Tertiary, Strength::Identical]
    {
        let mut t = sample();
        t.tailorings[0].2.settings.strength = Some(strength);
        assert_eq!(LocaleTables::from_bytes(&t.to_bytes()).unwrap(), t);
    }
}

#[test]
fn other_locale_bytes_are_refused() {
    let bytes = sample().to_bytes();
    let mut other = bytes.clone();
    other[7] = b'9';
    assert!(LocaleTables::from_bytes(&other).unwrap_err().to_string().contains("another format"));
    for cut in [0, 9, 20, bytes.len() - 1] {
        assert!(LocaleTables::from_bytes(&bytes[..cut]).is_err(), "{cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(LocaleTables::from_bytes(&longer).unwrap_err().to_string().contains("left over"));
    // The first bundle's name is "aa": not UTF-8.
    let mut bad = bytes.clone();
    bad[16] = 0xFF;
    assert!(LocaleTables::from_bytes(&bad).unwrap_err().to_string().contains("UTF-8"));
    // The settings of the first tailoring follow its bundle "root" and type "x".
    let settings = find_settings(&bytes);
    let mut bad = bytes.clone();
    bad[settings] = 9;
    assert!(LocaleTables::from_bytes(&bad).unwrap_err().to_string().contains("strength"));
    let mut bad = bytes.clone();
    bad[settings + 1] = 9;
    assert!(LocaleTables::from_bytes(&bad).unwrap_err().to_string().contains("option value"));
    let empty = LocaleTables::default();
    assert!(empty.model().is_err());
    assert!(LocaleModel::new(BTreeMap::new()).is_err());
}

/// Where the settings of the first tailoring start: after its bundle and type names.
fn find_settings(bytes: &[u8]) -> usize {
    let x = [1, 0, 0, 0, b'x'];
    bytes.windows(5).rposition(|w| w == x).unwrap() + 5
}

#[test]
fn only_the_locales_of_a_program_are_selected() {
    let all = LocaleTables::from_bytes(rt_cldr::COLLATION_LOCALES).unwrap();
    let some = all.select(&["es_MX", "zh_TW", "nb"]);
    let names: BTreeSet<&str> = some.bundles.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        BTreeSet::from(["es", "nb", "no", "root", "zh", "zh_Hant", "zh_Hant_TW", "zh_TW"])
    );
    let of = |tables: LocaleTables| {
        Collations::new(rt_collation::Tables::from_bytes(rt_cldr::COLLATION_ROOT).unwrap(), tables)
            .unwrap()
    };
    let (some, all) = (of(some), of(all));
    for id in ["es", "es_MX@collation=trad", "zh_TW", "zh@collation=pinyin", "nb", "en"] {
        for (a, b) in [("ñ", "nz"), ("ch", "cz"), ("一", "丁"), ("å", "z"), ("乙", "七")] {
            assert_eq!(
                some.compare(&some.collation(id), a, b),
                all.compare(&all.collation(id), a, b),
                "{id} {a} {b}"
            );
        }
    }
    // What was not selected sorts as the root.
    assert_eq!(some.collation("sv"), Collation::default());
    assert!(LocaleTables::default().select(&["es"]).bundles.is_empty());
}

#[test]
fn collations_refuse_wrong_tables() {
    let root = rt_cldr::COLLATION_ROOT;
    assert!(Collations::from_bytes(b"", rt_cldr::COLLATION_LOCALES).is_err());
    assert!(Collations::from_bytes(root, b"").is_err());
    assert!(Collations::from_bytes(root, &LocaleTables::default().to_bytes()).is_err());
    let mut twice = sample();
    twice.tailorings[0].2.settings.reorder = Some(vec!["Grek".into(), "Grek".into()]);
    let e = Collations::from_bytes(root, &twice.to_bytes()).unwrap_err();
    assert!(e.starts_with("root x: [reorder]"), "{e}");
}
