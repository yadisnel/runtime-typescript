//! The bundles of CLDR: what a locale inherits, aliases, the part of some locales, and bytes that are not of bundles.

use std::collections::BTreeMap;

use rt_cldr::{BUNDLES, Bundles, InvalidBundles, Node, Value, Writer};

fn table(writer: &mut Writer, entries: &[(&str, Node)]) -> Node {
    writer.table(&entries.iter().map(|(key, node)| ((*key).to_owned(), *node)).collect::<BTreeMap<_, _>>())
}

/// Bundles of three locales and another name of one, with every kind of value.
fn sample() -> Vec<u8> {
    let w = &mut Writer::default();
    let [one, two, three, nothing] = ["one", "two", "three", "∅∅∅"].map(|text| w.string(text));
    let ints = w.ints(&[1, -2]);
    let days = w.array(&[one, two]);
    let [to_days, round, away] = ["/LOCALE/days", "/LOCALE/round", "/LOCALE/names/x"].map(|path| w.alias(path));
    let names = table(w, &[("a", one), ("b", two), ("c", three)]);
    let deep = table(w, &[("moved", to_days)]);
    let root = [
        ("days", days),
        ("other", to_days),
        ("round", round),
        ("names", names),
        ("more", away),
        ("deep", deep),
        ("ints", ints),
    ];
    let root = table(w, &root);
    let es_names = table(w, &[("a", three), ("b", nothing)]);
    let es_days = w.array(&[three, one]);
    let es = table(w, &[("names", es_names), ("days", es_days)]);
    let names = table(w, &[("d", one)]);
    let mexico = table(w, &[("names", names)]);
    let latin = table(w, &[]);
    let name = w.string("es_MX");
    let alias = table(w, &[("%%ALIAS", name)]);
    let locales =
        table(w, &[("root", root), ("es", es), ("es_419", latin), ("es_MX", mexico), ("mx", alias), ("fr", latin)]);
    let parent = w.string("es_419");
    let parents = table(w, &[("es_MX", parent)]);
    let supplemental = table(w, &[("parents", parents)]);
    let all = table(w, &[("locales", locales), ("supplemental", supplemental)]);
    std::mem::take(w).finish(all)
}

#[test]
fn a_locale_inherits_from_its_parents() {
    let bytes = sample();
    let all = Bundles::new(&bytes).unwrap();
    assert_eq!(all.chain("es_MX"), ["es_MX", "es_419", "es", "root"]);
    assert_eq!(all.chain("mx"), ["es_MX", "es_419", "es", "root"]);
    assert_eq!(all.chain("de_Latn_DE"), ["de_Latn_DE", "de_Latn", "de", "root"]);
    assert_eq!(all.chain("root"), ["root"]);
    assert_eq!(all.locales(), ["es", "es_419", "es_MX", "fr"]);
    let mexico = all.open("locales", "mx");
    assert_eq!(mexico.str("names/a"), Some("three"));
    assert_eq!(mexico.str("names/d"), Some("one"));
    assert_eq!(mexico.str("names/c"), Some("three"), "of the root");
    assert_eq!(mexico.str("names/b"), None, "es says that it has none");
    let names = mexico.entries("names");
    assert_eq!(
        names.into_iter().map(|(k, v)| (k, v.as_str().unwrap())).collect::<Vec<_>>(),
        [("a", "three"), ("c", "three"), ("d", "one")]
    );
    assert_eq!(all.open("nothing", "es").get("names"), None);
}

#[test]
fn the_tables_of_a_path_go_from_the_locale_to_the_root() {
    let bytes = sample();
    let all = Bundles::new(&bytes).unwrap();
    let mexico = all.open("locales", "es_MX");
    let keys: Vec<Vec<&str>> =
        mexico.tables("names").into_iter().map(|table| table.iter().map(|(key, _)| key).collect()).collect();
    assert_eq!(keys, [vec!["d"], vec!["a", "b"], vec!["a", "b", "c"]]);
    assert!(mexico.tables("days").is_empty(), "an array is no table");
    assert!(mexico.tables("nothing").is_empty());
}

#[test]
fn an_alias_goes_on_from_the_locale() {
    let bytes = sample();
    let all = Bundles::new(&bytes).unwrap();
    let es = all.open("locales", "es");
    assert_eq!(es.str("other/0"), Some("three"), "the days of es, though the alias is in the root");
    assert_eq!(es.str("deep/moved/1"), Some("one"));
    assert_eq!(all.open("locales", "fr").str("other/0"), Some("one"));
    assert_eq!(es.get("round"), None, "it is an alias of itself");
    assert_eq!(es.get("more"), None);
    assert!(es.entries("round").is_empty());
    let root = all.open("locales", "root").get("").and_then(Value::as_table).unwrap();
    assert_eq!(root.get("other"), None, "a table does not follow aliases");
    assert_eq!(root.iter().map(|(key, _)| key).collect::<Vec<_>>(), ["days", "deep", "ints", "names"]);
}

#[test]
fn values_have_their_kind() {
    let bytes = sample();
    let all = Bundles::new(&bytes).unwrap();
    let root = all.open("locales", "root");
    let kinds = ["names/a", "names", "days", "ints"].map(|path| {
        let value = root.get(path).unwrap();
        [value.as_str().is_some(), value.as_table().is_some(), value.as_array().is_some(), value.as_ints().is_some()]
    });
    assert_eq!(kinds.map(|kind| kind.iter().position(|is| *is)), [Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(root.get("ints").and_then(Value::as_ints).unwrap().iter().collect::<Vec<_>>(), [1, -2]);
    let days = root.get("days").and_then(Value::as_array).unwrap();
    assert_eq!(days.iter().filter_map(Value::as_str).collect::<Vec<_>>(), ["one", "two"]);
    assert_eq!(days.get(2), None);
    for path in ["days/2", "days/x", "names/a/b", "nothing"] {
        assert_eq!(root.get(path), None, "{path}");
    }
}

#[test]
fn a_part_has_what_its_locales_inherit() {
    let bytes = sample();
    let all = Bundles::new(&bytes).unwrap();
    let part = all.select(&["mx"]);
    assert_eq!(Bundles::new(&part).unwrap().locales(), ["es", "es_419", "es_MX"]);
    assert_eq!(Bundles::new(&part).unwrap().open("locales", "mx").str("names/d"), Some("one"));
    let part = all.select(&["fr", "de"]);
    let part = Bundles::new(&part).unwrap();
    assert_eq!(part.locales(), ["fr"]);
    assert_eq!(part.open("locales", "de").str("other/1"), Some("two"), "of the root");
    assert_eq!(part.chain("es_MX")[1], "es_419", "the parents go in every part");
}

#[test]
fn other_bytes_are_an_error_or_have_nothing() {
    let good = sample();
    assert_eq!(Bundles::new(b"").unwrap_err(), InvalidBundles);
    assert_eq!(InvalidBundles.to_string(), "the data is not of the bundles of rt-cldr");
    for length in 0..good.len() {
        if let Ok(all) = Bundles::new(&good[..length]) {
            assert!(Bundles::new(&all.select(&["es_MX"])).is_ok(), "a part has the form of the whole");
        }
    }
    for at in 0..good.len() {
        for value in [0, 1, 2, 5, 0x7F, 0xFF] {
            let mut bad = good.clone();
            bad[at] = value;
            if let Ok(all) = Bundles::new(&bad) {
                let es = all.open("locales", "es_MX");
                assert!(es.entries("names").len() <= bad.len());
                assert!(es.str("other/0").is_none_or(|text| text.len() < bad.len()));
            }
        }
    }
}

#[test]
fn the_data_of_cldr() {
    let all = Bundles::new(BUNDLES).unwrap();
    assert!(all.locales().len() > 900);
    let part = all.select(&["es_MX"]);
    assert!(part.len() < 1_000_000, "{} bytes", part.len());
    let part = Bundles::new(&part).unwrap();
    for bundles in [&all, &part] {
        let mexico = bundles.open("locales", "es_MX");
        assert_eq!(mexico.str("NumberElements/latn/symbols/decimal"), Some("."));
        assert_eq!(mexico.str("calendar/gregorian/dayNames/stand-alone/wide/1"), Some("lunes"));
        assert_eq!(mexico.str("calendar/buddhist/monthNames/format/wide/0"), Some("enero"));
        assert_eq!(bundles.open("region", "es_MX").str("Countries/DE"), Some("Alemania"));
        assert_eq!(bundles.supplemental("likelySubtags").unwrap().get("es"), Some(Value::Str("es_Latn_ES")));
        assert!(bundles.supplemental("plurals").is_some());
    }
}

#[test]
fn a_locale_without_its_script_reads_the_data_of_the_likely_one() {
    let all = Bundles::new(BUNDLES).unwrap();
    assert_eq!(all.chain("zh_TW")[0], "zh_Hant_TW");
    assert!(all.chain("kk_CN").iter().any(|bundle| bundle.starts_with("kk_Arab")));
    assert!(all.has("es_MX") && all.has("zh_Hant_TW"));
    assert!(!all.has("qq") && !all.has("es_QQ"));
}

#[test]
fn a_part_keeps_the_digits_of_the_currencies() {
    let all = Bundles::new(BUNDLES).unwrap();
    let part = all.select(&["es_MX"]);
    let part = Bundles::new(&part).unwrap();
    for bundles in [&all, &part] {
        let data = bundles.without_locale("curr").expect("the data of the currencies");
        let currencies = data.get("CurrencyMeta").and_then(Value::as_table).unwrap();
        assert!(currencies.get("JPY").is_some(), "the digits of the yen");
    }
}
