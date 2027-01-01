//! Domain names against the Web Platform Tests. `rt-cldrgen` runs the file of UTS #46 whole.

mod support;

use std::ops::RangeInclusive;

use rt_std_web::idna::{to_ascii, to_unicode};
use rt_std_web::url::{Part, Url};
use support::{cases, field, json};

/// The block that Unicode 18 has and Unicode 17, the version of rt, has not.
const SMALL_SEAL: RangeInclusive<char> = '\u{3d000}'..='\u{3fc3f}';

fn check(text: &str, at_least: usize) {
    let tests = json(text);
    let (mut wrong, mut read) = (Vec::new(), 0);
    for case in cases(&tests) {
        let input = field(case, "input").unwrap();
        if input.is_empty() {
            // Its host is the `x` after the slashes.
            continue;
        }
        let given = Url::parse(&format!("https://{input}/x"), None).map(|url| url.part(Part::Host));
        read += 1;
        // The tests are of Unicode 18, which added the small seal script. In Unicode 17 no domain has it.
        let expected = field(case, "output").filter(|_| !input.contains(|c| SMALL_SEAL.contains(&c)));
        if given.as_deref() != expected {
            wrong.push(format!("{input:?}: {given:?}, not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {read}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(read >= at_least, "{read} tests");
}

#[test]
fn the_platform_tests_of_domains() {
    check(include_str!("data/wpt/toascii.json"), 80);
}

#[test]
fn the_platform_tests_from_the_file_of_unicode() {
    check(include_str!("data/wpt/IdnaTestV2.json"), 2000);
}

#[test]
fn a_domain_goes_to_ascii_and_back() {
    assert_eq!(to_ascii("Español.ES").as_deref(), Some("xn--espaol-zwa.es"));
    assert_eq!(to_unicode("xn--espaol-zwa.es"), ("español.es".to_owned(), true));
    assert_eq!(to_ascii("EXAMPLE.com").as_deref(), Some("example.com"));
    // A label that decodes to ASCII, to nothing or that does not decode.
    for label in ["xn--a-", "xn--", "xn--a\u{e9}", "xn--99999999", "xn--a", "xn--b!"] {
        assert_eq!(to_ascii(label), None, "{label}");
    }
    assert_eq!(to_unicode("a.xn--99999999"), ("a.xn--99999999".to_owned(), false));
}

#[test]
fn text_from_right_to_left_follows_its_rule() {
    // The first letter says the direction of the label, which has only what goes with it.
    assert!(to_ascii("\u{5d0}1").is_some());
    assert!(to_ascii("\u{5d0}a").is_none());
    assert!(to_ascii("a\u{5d0}").is_none());
    assert!(to_ascii("1\u{5d0}").is_none());
    assert!(to_ascii("\u{5d0}-").is_none());
    assert!(to_ascii("\u{5d0}1\u{660}").is_none());
    // A label that is not from right to left keeps the rule when another one is.
    assert!(to_ascii("1a.\u{5d0}").is_none());
    assert!(to_ascii("a1.\u{5d0}").is_some());
}

/// The cost of a label goes with the square of its length, and no name of a network is that long.
#[test]
fn a_domain_outside_ascii_has_a_most_length() {
    assert!(to_ascii(&"\u{f1}".repeat(1000)).is_some());
    assert_eq!(to_ascii(&"\u{f1}".repeat(1001)), None);
    assert_eq!(to_ascii(&format!("xn--{}", "a".repeat(997))), None);
    assert!(!to_unicode(&"\u{f1}.".repeat(501)).1);
    // One in ASCII needs no work.
    assert!(to_ascii(&"a".repeat(5000)).is_some());
}
