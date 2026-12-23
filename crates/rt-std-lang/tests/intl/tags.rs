//! The canonical form of the tags of locales.

use rt_cldr::{BUNDLES, Bundles};
use rt_std_lang::intl::tag::Tag;

#[test]
fn the_canonical_forms_are_those_of_node() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let mut wrong = Vec::new();
    for line in include_str!("tags.tsv").lines() {
        let (tag, expected) = line.split_once('\t').unwrap();
        let given = Tag::canonical(&bundles, tag).map(|tag| tag.to_string()).unwrap_or_default();
        if given != expected {
            wrong.push(format!("{tag}: {expected}, not {given}"));
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_tag_says_its_language_and_its_keywords() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    let tag = Tag::canonical(&bundles, "ES-mx-u-kn-nu-latn").unwrap();
    assert_eq!(tag.language_tag(), "es-MX");
    assert_eq!((tag.keyword("nu"), tag.keyword("kn"), tag.keyword("ca")), (Some("latn"), Some(""), None));
}

#[test]
fn a_language_that_node_does_not_replace_follows_the_table_of_cldr() {
    let bundles = Bundles::new(BUNDLES).unwrap();
    for (tag, expected) in [("tw", "ak"), ("bh", "bho"), ("sgn-NO", "nsi")] {
        assert_eq!(Tag::canonical(&bundles, tag).unwrap().to_string(), expected);
    }
}
