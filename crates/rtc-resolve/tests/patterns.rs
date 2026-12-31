//! The patterns that a program writes for `route`, with the same cases as `crates/rtc-tests/std/http/routes-in-code.ts`.

use rtc_resolve::patterns::{are_same, parameters, problem};

#[test]
fn a_wrong_pattern_says_why() {
    let wrong = [
        ("users", "it does not begin with `/`"),
        ("", "it does not begin with `/`"),
        ("/users/", "it has an empty segment"),
        ("/a//b", "it has an empty segment"),
        ("/../a", "no path has the segment `..`"),
        ("/:", "`:` has no name of a parameter"),
        ("/:1st", "`:1st` has no name of a parameter"),
        ("/:a-b", "`:a-b` has no name of a parameter"),
        ("/*rest/more", "`*rest` is not at the end"),
        ("/v:id", "the parameter in `v:id` is not a whole segment"),
        ("/:id/x/:id", "it has the parameter `id` twice"),
        ("/a?b", "it has `?`"),
        ("/a%20b", "it has `%`"),
        ("/_rt/health", "the runtime answers the paths under `/_rt/`"),
    ];
    for (pattern, why) in wrong {
        assert_eq!(problem(pattern).as_deref(), Some(why), "{pattern}");
    }
}

#[test]
fn a_right_pattern_has_its_parameters() {
    let right: [(&str, &[&str]); 6] = [
        ("/", &[]),
        ("/a.b/c-d", &[]),
        ("/:id/:other", &["id", "other"]),
        ("/*rest", &["*rest"]),
        ("/_runtime", &[]),
        ("/ñandú/:año", &["año"]),
    ];
    for (pattern, names) in right {
        assert_eq!((problem(pattern), parameters(pattern)), (None, names.iter().map(|n| (*n).to_owned()).collect()));
    }
}

#[test]
fn the_names_of_the_parameters_do_not_tell_two_routes_apart() {
    assert!(are_same("/a/:id", "/a/:name") && are_same("/*a", "/*b") && are_same("/a", "/a"));
    assert!(!are_same("/a/:id", "/a/*rest") && !are_same("/a", "/b"));
}
