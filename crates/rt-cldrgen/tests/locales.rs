//! The loader on synthetic bundles: type fallbacks, inherited defaults, and the files and data
//! it refuses.

use std::collections::BTreeMap;

use rt_cldrgen::locales::{Bundle, IcuCollations};

fn bundle(default: Option<&str>, types: &[&str]) -> Bundle {
    Bundle {
        default: default.map(str::to_owned),
        collations: types.iter().map(|t| (t.to_string(), format!("&{t}<x"))).collect(),
        has_collations: true,
        ..Bundle::default()
    }
}

fn data() -> IcuCollations {
    let mut b = BTreeMap::new();
    b.insert("root".to_owned(), bundle(Some("standard"), &["standard", "search"]));
    b.insert("xx".to_owned(), bundle(Some("phone"), &["phone", "searchab", "trad"]));
    b.insert("xx_YY".to_owned(), Bundle::default());
    b.insert("xx_Zzzz".to_owned(), bundle(Some("trad"), &[]));
    IcuCollations::new(b).unwrap()
}

#[test]
fn defaults_and_types_come_from_the_nearest_bundle_that_has_them() {
    let icu = data();
    let r = icu.resolve("xx_YY");
    assert_eq!(
        (r.valid.as_str(), r.locale.as_str(), r.collation.as_str()),
        ("xx_YY", "xx", "phone")
    );
    let r = icu.resolve("xx_Zzzz@collation=phone");
    assert_eq!((r.valid.as_str(), r.locale.as_str()), ("xx_Zzzz@collation=phone", "xx"));
    let r = icu.resolve("xx_Zzzz@Collation=SEARCHAB;other=1");
    assert_eq!(r.valid, "xx_Zzzz@collation=searchab");
    let r = icu.resolve("xx@collation=searchcd");
    assert_eq!((r.valid.as_str(), r.locale.as_str()), ("xx@collation=search", "root"));
    let r = icu.resolve("xx@collation=search");
    assert_eq!(r.collation, "search");
    let r = icu.resolve("xx@collation=;x");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("xx", "phone"));
    assert_eq!(icu.resolve("").valid, "");
    assert!(!icu.accepts(""));
    let r = icu.resolve("xx@collation=none");
    assert_eq!((r.valid.as_str(), r.collation.as_str()), ("xx", "phone"));
    assert_eq!(icu.rules("xx_YY", "trad"), Some(("xx", "&trad<x")));
    assert_eq!(icu.rules("xx", "none"), None);
    assert_eq!(
        icu.accepted(),
        [
            "xx",
            "xx@collation=search",
            "xx@collation=searchab",
            "xx@collation=standard",
            "xx@collation=trad",
            "xx_YY",
            "xx_YY@collation=search",
            "xx_YY@collation=searchab",
            "xx_YY@collation=standard",
            "xx_YY@collation=trad",
            "xx_Zzzz",
            "xx_Zzzz@collation=phone",
            "xx_Zzzz@collation=search",
            "xx_Zzzz@collation=searchab",
            "xx_Zzzz@collation=standard",
        ]
    );
}

#[test]
fn without_any_default_the_default_is_standard() {
    let mut b = BTreeMap::new();
    b.insert("root".to_owned(), bundle(None, &["standard", "other"]));
    b.insert("yy".to_owned(), Bundle::default());
    let icu = IcuCollations::new(b).unwrap();
    let r = icu.resolve("yy");
    assert_eq!(
        (r.valid.as_str(), r.locale.as_str(), r.collation.as_str()),
        ("yy", "root", "standard")
    );
    assert!(icu.accepts("yy@collation=other"));
}

#[test]
fn a_root_without_standard_is_refused() {
    assert!(IcuCollations::new(BTreeMap::new()).is_err());
    let mut b = BTreeMap::new();
    b.insert("root".to_owned(), bundle(None, &["search"]));
    assert!(IcuCollations::new(b).is_err());
}

#[test]
fn bundle_files_are_read_and_checked() {
    let root =
        r#"root{ collations{ default{"standard"} standard{ Sequence{""} Version{"29"} } } }"#;
    let read = |name: &str, text: Option<&str>| {
        let mut files = BTreeMap::from([("coll/root.txt".to_owned(), root.to_owned())]);
        files.extend(text.map(|text| (format!("coll/{name}.txt"), text.to_owned())));
        IcuCollations::read(&files, "coll/")
    };
    let icu = read("aa", Some("aa{ Version{\"1\"} }")).unwrap();
    assert!(icu.accepts("aa"));
    // The other spellings of a locale are not read.
    assert!(
        read("aa__PHONEBOOK", Some("not a bundle")).is_ok()
            && read("aa_", Some("not a bundle")).is_ok()
    );
    let icu = read("bb", Some("bb{ \"%%ALIAS\"{\"root\"} }")).unwrap();
    assert_eq!(icu.resolve("bb").locale, "root");
    for (bad, text, why) in [
        ("syntax", "syntax{", "a table without its '}'"),
        ("named", "other{}", "the bundle is named other"),
        (
            "default",
            "default{ collations{ default{ a{\"b\"} } } }",
            "a default that is not a string",
        ),
        (
            "rules",
            "rules{ collations{ standard{ Version{\"1\"} } } }",
            "collation standard without its rules",
        ),
    ] {
        let e = read(bad, Some(text)).unwrap_err();
        assert!(e.starts_with(&format!("coll/{bad}.txt: ")) && e.contains(why), "{e}");
    }
}
