//! The requests that a core is answering (017 FR-007).

use std::time::{Duration, Instant};

use rt_runtime::requests::{begin, report};

#[test]
fn the_report_has_the_requests_under_way_with_their_age() {
    assert_eq!(report(Instant::now()), "requests under way: 0\n");
    let first = begin("GET /slow");
    let second = begin("POST /users");
    assert_eq!((first.name(), second.name()), ("GET /slow", "POST /users"));
    let later = Instant::now() + Duration::from_secs(2);
    let lines = report(later);
    let lines: Vec<&str> = lines.lines().collect();
    assert_eq!(lines[0], "requests under way: 2");
    assert!(lines[1].starts_with("    GET /slow 2.0") && lines[1].ends_with(" s"), "{}", lines[1]);
    assert!(lines[2].starts_with("    POST /users 2.0"), "{}", lines[2]);
}

#[test]
fn a_request_that_ends_leaves_its_place_to_the_next_one() {
    let first = begin("GET /a");
    let second = begin("GET /b");
    drop(first);
    let third = begin("GET /c");
    let names = |text: &str| -> Vec<String> {
        text.lines().skip(1).filter_map(|line| line.split_whitespace().nth(1)).map(str::to_owned).collect()
    };
    // The third is the newest, although it has the place of the first.
    assert_eq!(names(&report(Instant::now())), ["/b", "/c"]);
    drop((second, third));
    assert_eq!(report(Instant::now()), "requests under way: 0\n");
}

#[test]
fn an_age_is_never_negative() {
    let before = Instant::now();
    let _request = begin("GET /");
    assert!(report(before).ends_with("GET / 0.000 s\n"));
}
