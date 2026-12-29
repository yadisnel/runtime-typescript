//! Versions and requirements: their order, their forms and the sets they make (059 `contracts/api-dependencies.md`).

use rt_pkg::range::{Range, Requirement};
use rt_pkg::version::Version;

fn version(text: &str) -> Version {
    Version::parse(text).unwrap_or_else(|| panic!("{text}"))
}

fn takes(requirement: &str, versions: &[&str]) -> Vec<bool> {
    let range = Requirement::parse(requirement).unwrap_or_else(|| panic!("{requirement}")).range;
    versions.iter().map(|text| range.contains(&version(text))).collect()
}

#[test]
fn the_order_is_that_of_semantic_versioning() {
    // Section 11 of the standard, with the numbers around them.
    let sorted = [
        "0.9.9",
        "1.0.0-0",
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.2.0",
        "1.10.0",
        "2.0.0",
    ];
    for pair in sorted.windows(2) {
        assert!(version(pair[0]) < version(pair[1]), "{pair:?}");
    }
    assert_eq!(version("1.0.0+a"), version("1.0.0+b"));
    for text in sorted.into_iter().chain(["1.0.0-x-y.7+build.007"]) {
        assert_eq!(version(text).to_string(), text);
    }
}

#[test]
fn a_wrong_version_is_none() {
    for text in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.2.3-",
        "1.2.3+",
        "1.2.3-01",
        "1.2.3-a..b",
        "v1.2.3",
        "1.2.x",
        "99999999999999999999.0.0",
    ] {
        assert!(Version::parse(text).is_none(), "{text}");
    }
}

#[test]
fn each_operator_takes_its_versions() {
    let versions = ["1.3.9", "1.4.0-rc.1", "1.4.0", "1.4.7", "1.5.0", "2.0.0-a", "2.0.0", "3.0.0"];
    let expected: [(&str, [u8; 8]); 18] = [
        ("1.4.0", [0, 0, 1, 0, 0, 0, 0, 0]),
        ("=1.4.0", [0, 0, 1, 0, 0, 0, 0, 0]),
        ("1.4", [0, 0, 1, 1, 0, 0, 0, 0]),
        ("1.4.x", [0, 0, 1, 1, 0, 0, 0, 0]),
        ("1", [1, 1, 1, 1, 1, 0, 0, 0]),
        ("*", [1, 1, 1, 1, 1, 1, 1, 1]),
        ("^1.4", [0, 0, 1, 1, 1, 0, 0, 0]),
        ("^1.4.0-rc.1", [0, 1, 1, 1, 1, 0, 0, 0]),
        ("~1.4.0", [0, 0, 1, 1, 0, 0, 0, 0]),
        ("~1", [1, 1, 1, 1, 1, 0, 0, 0]),
        (">=1.4 <2", [0, 0, 1, 1, 1, 0, 0, 0]),
        (">= 1.4.7  < 2.0.0", [0, 0, 0, 1, 1, 0, 0, 0]),
        (">1.4", [0, 0, 0, 0, 1, 1, 1, 1]),
        (">1.4.0", [0, 0, 0, 1, 1, 1, 1, 1]),
        ("<=1.4", [1, 1, 1, 1, 0, 0, 0, 0]),
        ("<=1.4.0", [1, 1, 1, 0, 0, 0, 0, 0]),
        ("<2.0.0-b", [1, 1, 1, 1, 1, 1, 0, 0]),
        ("1.3.9 || >=2", [1, 0, 0, 0, 0, 0, 1, 1]),
    ];
    for (requirement, wanted) in expected {
        assert_eq!(takes(requirement, &versions), wanted.map(|one| one == 1), "{requirement}");
    }
}

#[test]
fn a_caret_stops_at_the_first_number_that_is_not_zero() {
    let versions = ["0.0.3", "0.0.4", "0.2.3", "0.2.9", "0.3.0", "0.9.0", "1.0.0"];
    for (requirement, wanted) in [
        ("^0.0.3", [1, 0, 0, 0, 0, 0, 0]),
        ("^0.2.3", [0, 0, 1, 1, 0, 0, 0]),
        ("^0.0", [1, 1, 0, 0, 0, 0, 0]),
        ("^0", [1, 1, 1, 1, 1, 1, 0]),
    ] {
        assert_eq!(takes(requirement, &versions), wanted.map(|one| one == 1), "{requirement}");
    }
}

#[test]
fn a_wrong_requirement_is_none() {
    for text in ["", " ", "^", "a", "1.2.3.4", "1.x.3", ">=1 ||", "^^1", "1,2", "latest", "1.4 - 2"] {
        assert_eq!(Requirement::parse(text), None, "{text}");
    }
}

#[test]
fn what_is_added_keeps_the_interface() {
    let one = Requirement::compatible(&version("2.1.3"));
    assert_eq!(Requirement::parse(&one.text).as_ref(), Some(&one));
    let exact = Requirement::exactly(&version("2.1.3-a"));
    assert_eq!(Requirement::parse(&exact.text).as_ref(), Some(&exact));
}

#[test]
fn the_sets_follow_the_laws_of_sets() {
    let texts = ["*", ">*", "1.4.0", "^1.2", "<1.3 || >=2", ">1.2.3", "<=2.0.0", "~0.3 || 1.x || 3.1.4-a", "<0.0.0"];
    let ranges = texts.map(|text| Requirement::parse(text).expect(text).range);
    for a in &ranges {
        assert_eq!(a.not().not(), *a);
        assert_eq!(a.and(&a.not()), Range::default());
        assert_eq!(a.or(&a.not()), Range::all());
        for b in &ranges {
            assert_eq!(a.and(b), b.and(a));
            assert_eq!(a.or(b), b.or(a));
            assert_eq!(a.and(b).not(), a.not().or(&b.not()));
            assert_eq!(a.or(&a.and(b)), *a);
        }
    }
}
