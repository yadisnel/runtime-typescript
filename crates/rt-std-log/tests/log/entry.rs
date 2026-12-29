//! The entries that the runtime itself writes (038 FR-003, FR-004).

use rt_std_log::entry::{Entry, Format, INFO, Levels, OFF, Value};

const FIELDS: [(&str, Value<'static>); 5] = [
    ("method", Value::Text("GET")),
    ("route", Value::Text("/a \"b\"")),
    ("status", Value::Whole(200)),
    ("duration_ms", Value::Decimal(1.25)),
    ("empty", Value::Text("")),
];

/// The entry at the end of a day.
fn entry(level: u8, trace: &'static str) -> Entry<'static> {
    let micros = 1_798_588_799_000_042;
    Entry { micros, level, message: "request", module: "rt:http", core: 3, trace, fields: &FIELDS }
}

fn hidden(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_line_of_json_has_the_names_of_rt_log() {
    let expected = concat!(
        r#"{"time":"2026-12-29T23:59:59.000042Z","level":"info","msg":"request","module":"rt:http","core":3,"#,
        r#""trace_id":"4bf9","method":"GET","route":"/a \"b\"","status":200,"duration_ms":1.25,"empty":""}"#,
        "\n"
    );
    assert_eq!(entry(INFO, "4bf9").line(Format::Json, &[]), expected);
    assert!(!entry(INFO, "").line(Format::Json, &[]).contains("trace_id"));
}

#[test]
fn a_line_of_words_quotes_what_is_no_word() {
    let expected = concat!(
        r#"2026-12-29T23:59:59.000042Z INFO  rt:http: request trace_id=4bf9 method=GET route="/a \"b\"" status=200 "#,
        r#"duration_ms=1.25 empty="""#,
        "\n"
    );
    assert_eq!(entry(INFO, "4bf9").line(Format::Text, &[]), expected);
}

#[test]
fn a_line_for_a_terminal_has_the_colour_of_its_level() {
    let line = entry(INFO, "").line(Format::Pretty, &[]);
    let start = "\u{1b}[2m23:59:59.000\u{1b}[0m \u{1b}[32mINFO \u{1b}[0m request\u{1b}[2m method=GET\u{1b}[0m";
    assert!(line.starts_with(start) && line.ends_with("\u{1b}[2m empty=\"\"\u{1b}[0m\n"), "{line:?}");
    for (level, colour, name) in [(0, 32, "TRACE"), (3, 33, "WARN "), (4, 31, "ERROR"), (5, 31, "FATAL")] {
        let line = entry(level, "").line(Format::Pretty, &[]);
        assert!(line.contains(&format!("\u{1b}[{colour}m{name}\u{1b}[0m")), "{line:?}");
    }
}

#[test]
fn a_hidden_field_does_not_show_its_value() {
    let hidden = hidden(&["method", "status"]);
    let line = entry(INFO, "").line(Format::Json, &hidden);
    assert!(line.contains(r#""method":"[redacted]","route":"/a \"b\"","status":"[redacted]""#), "{line}");
    let line = entry(INFO, "").line(Format::Text, &hidden);
    assert!(line.contains(r#" method=[redacted] "#) && line.contains(r#" status="[redacted]" "#), "{line}");
}

#[test]
fn a_time_before_1970_is_a_time_too() {
    let line = Entry { micros: -1, ..entry(INFO, "") }.line(Format::Json, &[]);
    assert!(line.starts_with(r#"{"time":"1969-12-31T23:59:59.999999Z""#), "{line}");
}

#[test]
fn a_format_has_its_name() {
    let formats = ["json", "text", "pretty", "yaml"].map(Format::named);
    assert_eq!(formats, [Format::Json, Format::Text, Format::Pretty, Format::Json]);
}

#[test]
fn a_module_has_the_level_of_its_longest_name() {
    let levels = Levels::read("warn, rt:sql=debug,rt:sql/pool = OFF,app=trace,app=error").expect("the levels");
    let least = ["rt:http", "rt:sql", "rt:sql/pool", "rt:sql/pool/a", "rt:sql/query", "app"];
    assert_eq!(least.map(|module| levels.least_of(module)), [3, 1, OFF, OFF, 1, 4]);
    assert_eq!(Levels::read("rt:sql=debug").map(|levels| levels.least_of("app")), Some(INFO));
}

#[test]
fn a_word_that_is_no_level_gives_none() {
    for text in ["", "loud", "info,", "info,rt:sql=", "rt:sql=2"] {
        assert_eq!(Levels::read(text), None, "{text}");
    }
}
