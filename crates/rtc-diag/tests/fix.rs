//! Making the changes of a rewrite (016 FR-009).

use rtc_diag::fix::apply;
use rtc_diag::{Edit, Span};

fn edit(start: u32, end: u32, text: &str) -> Edit {
    Edit { span: Span { file: 0, start, end }, text: text.to_owned() }
}

fn made(text: &str, edits: &[Edit]) -> (String, Vec<String>) {
    let rewritten = apply(text, edits).expect("applies");
    let lines = rewritten.lines().into_iter().map(str::to_owned).collect();
    (rewritten.text, lines)
}

#[test]
fn edits_are_made_in_the_order_of_the_text() {
    let (text, lines) = made("var a;\nvar b;\n", &[edit(7, 10, "let"), edit(0, 3, "let")]);
    assert_eq!(text, "let a;\nlet b;\n");
    assert_eq!(lines, ["let a;", "let b;"]);
}

#[test]
fn the_lines_of_a_rewrite_are_those_it_touches_once_each() {
    // An inserted line is one line, though it ends where the next starts.
    assert_eq!(made("b\nc\n", &[edit(0, 0, "a\n")]).1, ["a"]);
    // Two changes of one line show it once.
    assert_eq!(made("x + y\nz\n", &[edit(0, 1, "a"), edit(4, 5, "b")]).1, ["a + b"]);
    // A deletion shows what is left of its line.
    assert_eq!(made("keep gone\n", &[edit(4, 9, "")]).1, ["keep"]);
    assert_eq!(made("a\nb", &[edit(2, 3, "c\nd")]).1, ["c", "d"]);
    assert_eq!(made("a\n", &[]).1, Vec::<String>::new());
}

#[test]
fn edits_that_overlap_or_fall_outside_are_refused() {
    assert_eq!(apply("abc", &[edit(0, 2, "x"), edit(1, 3, "y")]), None);
    assert_eq!(apply("abc", &[edit(2, 1, "x")]), None);
    assert_eq!(apply("abc", &[edit(2, 9, "x")]), None);
    assert_eq!(apply("abc", &[edit(9, 9, "x")]), None);
    assert_eq!(apply("é", &[edit(1, 2, "x")]), None);
}
