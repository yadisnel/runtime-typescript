//! The JSON form (016 FR-003): the object of the contract, field by field.

use rtc_diag::json::render;
use rtc_diag::{Diagnostic, Report, Source, Span};

#[test]
fn the_object_of_the_contract() {
    let text = "\n\n  const n = counters[route];\n";
    let span = Span { file: 0, start: 14, end: 29 };
    let diagnostic = Diagnostic::error("strict::dynamic-key", "dynamic key access on an object")
        .at(span, "no fixed shape")
        .help("use a typed map")
        .edit(Span { file: 0, start: 0, end: 0 }, "import { HashMap } from \"rt:collections\";\n");
    let shown = render(&Report::new(vec![diagnostic]), &[Source::project("src/routes/stats.ts", text)]);
    let expected = concat!(
        r#"{"code":"strict::dynamic-key","severity":"error","message":"dynamic key access on an object","#,
        r#""file":"src/routes/stats.ts","start":{"line":3,"column":13,"offset":14},"#,
        r#""end":{"line":3,"column":28,"offset":29},"#,
        r#""labels":[{"span":{"start":14,"end":29},"text":"no fixed shape"}],"#,
        r#""help":"use a typed map","#,
        r#""edits":[{"file":"src/routes/stats.ts","start":0,"end":0,"#,
        r#""text":"import { HashMap } from \"rt:collections\";\n"}],"notes":[]}"#,
        "\n"
    );
    assert_eq!(shown, expected);
}

#[test]
fn a_label_of_another_file_names_it_and_a_project_diagnostic_has_no_place() {
    let sources = [Source::project("a.ts", "x"), Source::project("b.ts", "y")];
    let (a, b) = (Span { file: 0, start: 0, end: 1 }, Span { file: 1, start: 0, end: 1 });
    let found = vec![
        Diagnostic::error("type::a", "m").at(a, "").label(b, "here"),
        Diagnostic::error("project::a", "old").label(b, "").note("n"),
    ];
    let expected = concat!(
        r#"{"code":"project::a","severity":"error","message":"old","#,
        r#""labels":[{"span":{"start":0,"end":1},"file":"b.ts","text":""}],"edits":[],"notes":["n"]}"#,
        "\n",
        r#"{"code":"type::a","severity":"error","message":"m","file":"a.ts","#,
        r#""start":{"line":1,"column":1,"offset":0},"end":{"line":1,"column":2,"offset":1},"#,
        r#""labels":[{"span":{"start":0,"end":1},"file":"b.ts","text":"here"}],"edits":[],"notes":[]}"#,
        "\n"
    );
    assert_eq!(render(&Report::new(found), &sources), expected);
}

#[test]
fn what_is_not_shown_is_a_line_of_its_own() {
    let at = |n| Diagnostic::error("type::a", "m").at(Span { file: 0, start: n, end: n }, "");
    let shown = render(&Report::new((0..103).map(at).collect()), &[Source::project("a.ts", "x".repeat(103))]);
    let last =
        r#"{"severity":"note","message":"3 more diagnostics in this file are not shown","file":"a.ts","hidden":3}"#;
    assert_eq!(shown.lines().last(), Some(last));
    assert_eq!(shown.lines().count(), 101);
}
