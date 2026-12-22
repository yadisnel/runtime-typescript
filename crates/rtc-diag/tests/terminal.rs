//! The terminal form (016 FR-002): the block of the contract and the layouts around it, compared as whole texts.

use rtc_diag::terminal::{colours, render};
use rtc_diag::{Diagnostic, Origin, Report, Severity, Source, Span};

/// The span of the only `piece` of `text`.
fn find(text: &str, piece: &str) -> Span {
    let start = text.find(piece).expect("the piece");
    assert_eq!(text.rfind(piece), Some(start), "`{piece}` is there once");
    let offset = |n: usize| u32::try_from(n).expect("a small text");
    Span { file: 0, start: offset(start), end: offset(start + piece.len()) }
}

fn show(diagnostic: Diagnostic, sources: &[Source]) -> String {
    let text = render(&Report::new(vec![diagnostic]), sources, false);
    let (block, _) = text.split_once("\n\n").expect("an empty line after the diagnostic");
    format!("{block}\n")
}

fn one(text: &str, diagnostic: Diagnostic) -> String {
    show(diagnostic, &[Source::project("src/a.ts", text)])
}

#[test]
fn the_block_of_the_contract() {
    let before = "\n".repeat(11);
    let text = format!("{before}const counters = {{}};\nfor (;;) {{\n  const n = counters[route];\n}}\n");
    let mut counters = find(&text, "{}");
    counters.start -= u32::try_from("const counters = ".len()).expect("short");
    let top = Span { file: 0, start: 0, end: 0 };
    let label = "the type of 'counters' has no fixed shape for a key of type 'string'";
    let diagnostic = Diagnostic::error("strict::dynamic-key", "dynamic key access on an object")
        .at(find(&text, "counters[route]"), label)
        .help("use a typed map")
        .edit(top, "import { HashMap } from \"rt:collections\";\n")
        .edit(counters, "const counters = new HashMap<string, i64>()");
    let expected = "\
error[strict::dynamic-key]: dynamic key access on an object
  --> src/routes/stats.ts:14:13
   |
14 |   const n = counters[route];
   |             ^^^^^^^^^^^^^^^ the type of 'counters' has no fixed shape for a key of type 'string'
   |
   = help: use a typed map
   |   import { HashMap } from \"rt:collections\";
   |   const counters = new HashMap<string, i64>();
";
    assert_eq!(show(diagnostic, &[Source::project("src/routes/stats.ts", text)]), expected);
}

#[test]
fn a_span_of_several_lines_has_a_bar_down_to_its_last() {
    let text = "const a = {\n  x: 1,\n  y: 2,\n};\n";
    let span = find(text, "{\n  x: 1,\n  y: 2,\n}");
    let expected = "\
error[type::a]: m
 --> src/a.ts:1:11
  |
1 |   const a = {
  |             ^
2 | |   x: 1,
3 | |   y: 2,
4 | | };
  | |_^ this object
";
    assert_eq!(one(text, Diagnostic::error("type::a", "m").at(span, "this object")), expected);
    // The line break a span ends with is not one line more.
    let line = Span { file: 0, start: 0, end: 12 };
    let expected = "error[type::a]: m\n --> src/a.ts:1:1\n  |\n1 | const a = {\n  | ^^^^^^^^^^^\n";
    assert_eq!(one(text, Diagnostic::error("type::a", "m").at(line, "")), expected);
}

#[test]
fn a_long_span_shows_its_first_lines_and_its_last() {
    let body = "  1;\n  2;\n  3;\n  4;\n  5;\n  6;\n  7;\n  8;\n  9;\n";
    let text = format!("f(\n{body});\n");
    let span = Span { file: 0, start: 1, end: u32::try_from(text.len() - 2).expect("short") };
    let expected = "\
error[type::a]: m
  --> src/a.ts:1:2
   |
 1 |   f(
   |    ^
 2 | |   1;
 3 | |   2;
 4 | |   3;
... |
11 | | );
   | |_^
";
    assert_eq!(one(&text, Diagnostic::error("type::a", "m").at(span, "")), expected);
}

#[test]
fn tabs_and_wide_characters_keep_the_carets_under_the_span() {
    let text = "\tconst 名前 = missing;\n";
    let expected = "\
error[type::a]: m
 --> src/a.ts:1:13
  |
1 |     const 名前 = missing;
  |                  ^^^^^^^ not found
";
    assert_eq!(one(text, Diagnostic::error("type::a", "m").at(find(text, "missing"), "not found")), expected);
    let expected = "error[type::a]: m\n --> src/a.ts:1:8\n  |\n1 |     const 名前 = missing;\n  |           ^^^^\n";
    assert_eq!(one(text, Diagnostic::error("type::a", "m").at(find(text, "名前"), "")), expected);
}

#[test]
fn labels_of_one_line_share_it_and_distant_lines_are_joined_by_dots() {
    let text = "let a = 1;\nlet b = 2;\n\nlet c = a + b;\n";
    let diagnostic = Diagnostic::error("type::a", "m")
        .at(find(text, "a + b"), "added here")
        .label(find(text, "c"), "for this")
        .label(find(text, "let a"), "the first\nof two");
    let expected = "\
error[type::a]: m
 --> src/a.ts:4:9
  |
1 | let a = 1;
  | ----- the first
  |       of two
...
4 | let c = a + b;
  |         ^^^^^ added here
  |     - for this
";
    assert_eq!(one(text, diagnostic), expected);
}

#[test]
fn a_block_and_a_line_of_one_file_follow_each_other() {
    let text = "f(\n  1);\ng();\n";
    let diagnostic = Diagnostic::error("type::a", "m").at(find(text, "g()"), "").label(find(text, "(\n  1)"), "call");
    let expected = "\
error[type::a]: m
 --> src/a.ts:3:1
  |
1 |   f(
  |    -
2 | |   1);
  | |____- call
3 | g();
  | ^^^
";
    assert_eq!(one(text, diagnostic), expected);
}

#[test]
fn other_files_follow_with_where_they_come_from() {
    let sources = [
        Source::project("src/a.ts", "run();\n"),
        Source {
            path: "map.ts".into(),
            text: "class M {}\n".into(),
            origin: Origin::Standard("rt:collections".into()),
        },
        Source { path: "lib/x.ts".into(), text: "x;\n".into(), origin: Origin::Dependency("acme/x".into()) },
    ];
    let diagnostic = Diagnostic::error("type::a", "m")
        .at(Span { file: 0, start: 0, end: 3 }, "")
        .label(Span { file: 1, start: 6, end: 7 }, "declared here")
        .label(Span { file: 2, start: 0, end: 1 }, "")
        .edit(Span { file: 2, start: 0, end: 1 }, "y");
    let expected = "\
error[type::a]: m
 --> src/a.ts:1:1
  |
1 | run();
  | ^^^
 ::: map.ts:1:7 (in rt:collections)
  |
1 | class M {}
  |       - declared here
 ::: lib/x.ts:1:1 (in dependency acme/x)
  |
1 | x;
  | -
  |
  = help: rewrite it as
  |   lib/x.ts:
  |   y;
";
    assert_eq!(show(diagnostic, &sources), expected);
}

#[test]
fn a_diagnostic_of_the_project_has_no_source() {
    let diagnostic = Diagnostic::error("project::a", "the file is old\nby a year")
        .severity(Severity::Warning)
        .help("run rt init\nand look at it")
        .note("one")
        .note("two");
    let expected = "\
warning[project::a]: the file is old
by a year
 = help: run rt init
         and look at it
 = note: one
 = note: two
";
    assert_eq!(show(diagnostic, &[]), expected);
}

#[test]
fn a_span_past_the_end_or_inside_a_character_is_clipped() {
    let at = |start, end| Diagnostic::error("type::a", "m").at(Span { file: 0, start, end }, "");
    let expected = "error[type::a]: m\n --> src/a.ts:1:3\n  |\n1 | é;\n  |   ^\n";
    assert_eq!(one("é;", at(90, 99)), expected);
    let expected = "error[type::a]: m\n --> src/a.ts:1:1\n  |\n1 | é;\n  | ^\n";
    assert_eq!(one("é;", at(1, 2)), expected);
    assert_eq!(one("\u{feff}é;", at(0, 2)), expected);
}

#[test]
fn a_rewrite_that_cannot_be_made_shows_its_help_alone() {
    let edit = |start, end| Span { file: 0, start, end };
    let diagnostic =
        Diagnostic::error("type::a", "m").at(edit(0, 1), "").help("do it").edit(edit(0, 3), "x").edit(edit(1, 2), "y");
    let expected = "error[type::a]: m\n --> src/a.ts:1:1\n  |\n1 | abc\n  | ^\n  |\n  = help: do it\n";
    assert_eq!(one("abc\n", diagnostic), expected);
}

#[test]
fn colours_mark_the_severity_and_the_frame() {
    let sources = [Source::project("a.ts", "x;\n")];
    let error = Diagnostic::error("type::a", "m").at(Span { file: 0, start: 0, end: 1 }, "here").note("n");
    let found = vec![
        error.clone().label(Span { file: 0, start: 1, end: 2 }, ""),
        Diagnostic { code: "lint::b", ..error.clone().severity(Severity::Warning) },
        Diagnostic { code: "lint::c", ..error.severity(Severity::Note) },
    ];
    let text = render(&Report::new(found), &sources, true);
    assert!(text.starts_with("\u{1b}[1;31merror[type::a]\u{1b}[0m\u{1b}[1m: m\u{1b}[0m\n"), "{text}");
    assert!(text.contains("\u{1b}[1;34m1 |\u{1b}[0m x;\n"), "{text}");
    assert!(text.contains("\u{1b}[1;31m^ here\u{1b}[0m\n"), "{text}");
    assert!(text.contains("\u{1b}[1;34m-\u{1b}[0m\n"), "{text}");
    assert!(text.contains("\u{1b}[1;33mwarning[lint::b]"), "{text}");
    assert!(text.contains("\u{1b}[1;32mnote[lint::c]"), "{text}");
    assert!(text.ends_with("\u{1b}[1m1 error, 1 warning\u{1b}[0m\n"), "{text}");
}

#[test]
fn colours_need_a_terminal_and_no_color_unset() {
    assert!(colours(true, None));
    assert!(colours(true, Some("")));
    assert!(!colours(true, Some("1")));
    assert!(!colours(false, None));
}

#[test]
fn the_files_with_more_than_the_limit_say_how_many_are_left() {
    let text = "x\n".repeat(102);
    let found: Vec<Diagnostic> = (0..102)
        .map(|n| Diagnostic::error("type::a", "m").at(Span { file: 0, start: n * 2, end: n * 2 + 1 }, ""))
        .collect();
    let shown = render(&Report::new(found), &[Source::project("a.ts", text)], false);
    let end = "note: 2 more diagnostics in this file are not shown\n --> a.ts\n\n102 errors\n";
    assert!(shown.ends_with(end), "{shown}");
    assert_eq!(shown.matches("error[type::a]").count(), 100);
    assert_eq!(render(&Report::default(), &[], false), "");
}
