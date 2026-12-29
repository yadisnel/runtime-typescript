//! The line of the log that each request leaves (033 FR-010).

use rt_abi::request_entry::Logged;
use rt_std_http::request_log::{Finished, RequestLog, path_of};

const DEBUG: u8 = 1;
const INFO: u8 = 2;
const WARN: u8 = 3;

const FINISHED: Finished<'static> = Finished {
    method: "GET",
    path: "/books/1",
    route: Some("/books/:id"),
    status: 200,
    bytes: 77,
    taken_micros: 1_250,
    trace: "4bf92f3577b34da6a3ce929d0e0e4736",
    micros: 1_798_588_799_000_042,
    core: 1,
};

fn set(settings: &'static [(&'static str, &'static str)], levels: Option<&str>) -> RequestLog {
    RequestLog::of(|key| settings.iter().find(|(own, _)| *own == key).map(|(_, value)| *value), levels)
}

fn never() -> f64 {
    unreachable!("a level that is written whole asks for no chance")
}

#[test]
fn a_line_has_the_route_and_no_path() {
    let expected = concat!(
        r#"{"time":"2026-12-29T23:59:59.000042Z","level":"info","msg":"request","module":"rt:http","core":1,"#,
        r#""trace_id":"4bf92f3577b34da6a3ce929d0e0e4736","method":"GET","route":"/books/:id","status":200,"#,
        r#""duration_ms":1.25,"bytes":77}"#,
        "\n"
    );
    assert_eq!(RequestLog::default().line(INFO, &FINISHED), expected);
}

#[test]
fn a_request_without_a_route_has_its_path() {
    let line = RequestLog::default().line(INFO, &Finished { route: None, ..FINISHED });
    assert!(line.contains(r#""method":"GET","path":"/books/1","status":200"#), "{line}");
}

#[test]
fn the_project_sets_the_form_and_the_names_that_are_hidden() {
    let log = set(&[("log.format", "text"), ("log.redact", "PATH,,ip")], None);
    let line = log.line(INFO, &Finished { route: None, ..FINISHED });
    assert!(line.contains("rt:http: request trace_id=") && line.contains(" path=[redacted] "), "{line}");
    let line = set(&[("build.mode", "development")], None).line(INFO, &FINISHED);
    assert!(line.starts_with("\u{1b}[2m23:59:59.000"), "{line:?}");
    let line = set(&[("build.mode", "development"), ("log.format", "json")], None).line(INFO, &FINISHED);
    assert!(line.starts_with('{'), "{line}");
}

#[test]
fn a_request_leaves_its_line_at_info() {
    let log = RequestLog::default();
    assert_eq!(log.level(Logged::Usual, never), Some(INFO));
    assert_eq!(log.level(Logged::At(WARN), never), Some(WARN));
    assert_eq!(log.level(Logged::At(DEBUG), never), None, "it is under `info`");
    assert_eq!(log.level(Logged::Never, never), None);
}

#[test]
fn a_project_turns_the_lines_off_and_a_folder_turns_them_on() {
    let log = set(&[("log.requests", "false")], None);
    assert_eq!(log.level(Logged::Usual, never), None);
    assert_eq!(log.level(Logged::At(INFO), never), Some(INFO));
}

#[test]
fn the_levels_of_the_environment_win() {
    let level = |settings, levels| set(settings, levels).level(Logged::Usual, never);
    assert_eq!(level(&[("log.level", "warn")], None), None);
    assert_eq!(level(&[("log.level", "warn,rt:http=info")], None), Some(INFO));
    assert_eq!(level(&[("log.level", "warn")], Some("debug")), Some(INFO));
    assert_eq!(level(&[("log.level", "warn")], Some("")), None, "an empty variable says nothing");
    assert_eq!(level(&[], Some("rt:http=off")), None);
    assert_eq!(level(&[], Some("loud")), Some(INFO), "what is no level leaves the usual one");
}

#[test]
fn the_program_changes_what_the_project_set() {
    let mut log = set(&[("log.level", "warn"), ("log.redact", "ip")], None);
    log.change("format=text\nlevel=debug\nredact=method\nother=1\nnothing");
    assert_eq!(log.level(Logged::At(DEBUG), never), Some(DEBUG));
    let line = log.line(INFO, &FINISHED);
    assert!(line.contains(" method=[redacted] route=/books/:id "), "{line}");
}

#[test]
fn a_part_of_the_lines_of_a_level_is_written() {
    let mut log = RequestLog::default();
    log.change("sample=1,1,0.5,0,1,1");
    assert_eq!(log.level(Logged::Usual, || 0.49), Some(INFO));
    assert_eq!(log.level(Logged::Usual, || 0.5), None);
    assert_eq!(log.level(Logged::At(WARN), || 0.0), None);
    assert_eq!(log.level(Logged::At(4), never), Some(4));
}

#[test]
fn a_target_has_its_path_without_its_query() {
    for (target, path) in [
        ("/a/b?token=1", "/a/b"),
        ("/a#b", "/a"),
        ("*", "*"),
        ("http://a.example/b?c=/d", "/b"),
        ("http://a.example", "/"),
        ("http://a.example?c=/d", "/"),
        ("/go/http://a.example/b", "/go/http://a.example/b"),
        ("", ""),
    ] {
        assert_eq!(path_of(target), path, "{target}");
    }
}
