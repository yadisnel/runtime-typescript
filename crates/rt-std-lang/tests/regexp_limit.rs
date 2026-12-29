//! The limit of steps that a project sets, which is of the whole process: this test has one of its own (056 FR-009).

use rt_std_lang::regexp::{Failure, Pattern, Text, limit_steps};

#[test]
fn the_project_sets_how_many_steps_a_search_has() {
    let pattern = Pattern::new(b"(a+)+!", b"").expect("valid");
    let text = Text::new(b"aaaaaaaaaaaa");
    let is_late = || pattern.exec(&text, 0).map(|_| ()) == Err(Failure::Steps);
    assert!(!is_late(), "a short text has steps enough");
    limit_steps(100);
    assert!(is_late());
    limit_steps(1_000_000);
    assert!(!is_late());
}
