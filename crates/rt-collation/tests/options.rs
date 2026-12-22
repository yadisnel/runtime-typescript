//! What each option does to the order of two strings.

mod support;

use std::cmp::Ordering::{Equal, Greater, Less};

use rt_collation::{Alternate, CaseFirst, Collation, MaxVariable, Strength};
use support::collations;

#[test]
fn what_each_option_does() {
    let all = collations();
    let base = Collation::default();
    let primary = Collation { strength: Strength::Primary, ..base };
    let secondary = Collation { strength: Strength::Secondary, ..base };
    let shifted = Collation { alternate: Alternate::Shifted, ..primary };
    let case_level = Collation { case_level: true, ..primary };
    let upper = Collation { case_first: CaseFirst::Upper, ..base };
    let numeric = Collation { numeric_ordering: true, ..base };
    let quaternary = Collation { strength: Strength::Quaternary, ..shifted };
    for (collation, a, b, order) in [
        (primary, "a", "á", Equal),
        (primary, "a", "A", Equal),
        (secondary, "a", "A", Equal),
        (secondary, "a", "á", Less),
        (base, "a", "A", Less),
        (case_level, "a", "á", Equal),
        (case_level, "a", "A", Less),
        (Collation { case_first: CaseFirst::Upper, ..case_level }, "a", "á", Equal),
        (Collation { case_first: CaseFirst::Upper, ..case_level }, "A", "a", Less),
        (Collation { case_level: true, ..upper }, "A", "a", Less),
        (upper, "A", "a", Less),
        (Collation { case_first: CaseFirst::Lower, ..base }, "a", "A", Less),
        (base, "10", "2", Less),
        (numeric, "2", "10", Less),
        (numeric, "a2b", "a10b", Less),
        (shifted, "a b", "ab", Equal),
        (shifted, "a-b", "ab", Equal),
        (quaternary, "a b", "ab", Less),
        (quaternary, "a-b", "ab", Less),
        (Collation { max_variable: MaxVariable::Space, ..shifted }, "a b", "ab", Equal),
        (Collation { max_variable: MaxVariable::Space, ..shifted }, "a-b", "ab", Less),
        (Collation { max_variable: MaxVariable::Symbol, ..shifted }, "a+b", "ab", Equal),
        (Collation { max_variable: MaxVariable::Symbol, ..shifted }, "a€b", "ab", Less),
        (Collation { max_variable: MaxVariable::Currency, ..shifted }, "a€b", "ab", Equal),
        (secondary, "aá", "áa", Less),
        (Collation { backwards: true, ..secondary }, "aá", "áa", Greater),
        (all.collation("de"), "of", "öf", Less),
        (all.collation("de@collation=phonebook"), "of", "öf", Greater),
        // Marks out of canonical order.
        (Collation { normalization: true, ..base }, "a\u{301}\u{323}", "a\u{323}\u{301}", Equal),
        // The identical level tells apart what is equal at every other.
        (Collation { strength: Strength::Identical, ..base }, "\u{1D400}", "A", Greater),
    ] {
        assert_eq!(all.compare(&collation, a, b), order, "{a} {b} {collation:?}");
    }
    assert_ne!(all.compare(&base, "a\u{301}\u{323}", "a\u{323}\u{301}"), Equal);
    // Sort keys compare as the strings.
    let key = |s: &str| all.sort_key(&base, s);
    assert!(key("ab") < key("abb") && key("abb") < key("ba"));
}
