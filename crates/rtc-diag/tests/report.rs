//! What a run shows: the order, the repeated ones, the limit and the verdict.

use rtc_diag::{Diagnostic, Report, Severity, Span};

fn at(code: &'static str, file: usize, start: u32) -> Diagnostic {
    Diagnostic::error(code, "m").at(Span { file, start, end: start + 1 }, "")
}

#[test]
fn diagnostics_go_by_file_and_position_and_once_each() {
    let project = Diagnostic::error("project::a", "one");
    let found = vec![
        at("type::b", 1, 0),
        at("type::a", 0, 9),
        at("type::a", 0, 3),
        Diagnostic { message: "said again".into(), ..at("type::a", 0, 9) },
        at("type::c", 0, 9),
        project.clone(),
        Diagnostic { message: "two".into(), ..project },
    ];
    let report = Report::new(found);
    let shown: Vec<(&str, &str, Option<u32>)> = report
        .diagnostics
        .iter()
        .map(|d| (d.code, d.message.as_str(), d.primary.as_ref().map(|p| p.span.start)))
        .collect();
    let expected = [
        ("project::a", "one", None),
        ("project::a", "two", None),
        ("type::a", "m", Some(3)),
        ("type::a", "m", Some(9)),
        ("type::c", "m", Some(9)),
        ("type::b", "m", Some(0)),
    ];
    assert_eq!(shown, expected);
    assert_eq!((report.errors, report.hidden.len()), (6, 0));
}

#[test]
fn a_file_shows_one_hundred_and_the_others_keep_theirs() {
    let mut found: Vec<Diagnostic> = (0..101).map(|n| at("type::a", 0, n)).collect();
    found.extend((0..100).map(|n| at("type::a", 1, n)));
    let report = Report::new(found);
    assert_eq!((report.diagnostics.len(), report.errors), (200, 201));
    assert_eq!(report.hidden, [(0, 1)]);
    assert_eq!(Report::hidden_note(1), "1 more diagnostic in this file is not shown");
}

#[test]
fn the_errors_of_a_file_take_their_place_before_its_warnings() {
    let mut found: Vec<Diagnostic> = (0..150).map(|n| at("lint::a", 0, n).severity(Severity::Warning)).collect();
    found.extend([200, 201].map(|n| at("type::a", 0, n)));
    let report = Report::new(found);
    let starts: Vec<u32> = report.diagnostics.iter().filter_map(|d| Some(d.primary.as_ref()?.span.start)).collect();
    assert_eq!(starts, (0..98).chain([200, 201]).collect::<Vec<u32>>());
    assert_eq!((report.errors, report.warnings), (2, 150));
    assert_eq!(report.hidden, [(0, 52)]);
}

#[test]
fn a_warning_fails_the_run_only_when_warnings_are_denied() {
    let warnings = Report::new(vec![at("lint::a", 0, 0).severity(Severity::Warning)]);
    assert!(!warnings.fails(false));
    assert!(warnings.fails(true));
    assert!(Report::new(vec![at("type::a", 0, 0)]).fails(false));
    let notes = Report::new(vec![at("lint::a", 0, 0).severity(Severity::Note)]);
    assert!(!notes.fails(true));
}

#[test]
fn the_summary_counts_errors_and_warnings() {
    let summary = |errors, warnings| Report { errors, warnings, ..Report::default() }.summary();
    assert_eq!(summary(0, 0), None);
    assert_eq!(summary(1, 0).as_deref(), Some("1 error"));
    assert_eq!(summary(0, 1).as_deref(), Some("1 warning"));
    assert_eq!(summary(2, 3).as_deref(), Some("2 errors, 3 warnings"));
}
