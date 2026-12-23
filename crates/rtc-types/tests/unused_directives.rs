//! What a comment that expects an error does (007 T023): nothing to the error (063, no comment turns the checker off),
//! and TS2578 where there is none, except in a file that asks not to be checked.

use rtc_types::{File, check};

/// The official number of each error of `text`, and the line it is on.
fn errors(text: &str) -> Vec<(u32, usize)> {
    let checked = check(&[File { name: "main.ts", text }]);
    let line = |start: u32| text[..start as usize].matches('\n').count() + 1;
    checked.diagnostics.iter().map(|d| (d.official, line(d.start))).collect()
}

#[test]
fn an_error_that_a_comment_expects_is_reported_and_the_comment_is_not() {
    let text = "// @ts-expect-error\n\n// more\nexport const text: string = 1;\n";
    assert_eq!(errors(text), [(0, 4)]);
}

#[test]
fn a_comment_that_expects_an_error_past_other_code_is_unused() {
    let text = "// @ts-expect-error\nexport const one = 1;\nexport const text: string = 1;\n";
    assert_eq!(errors(text), [(0, 3), (2578, 1)]);
}

#[test]
fn a_file_that_asks_not_to_be_checked_has_no_unused_comment() {
    assert_eq!(errors("// @ts-nocheck\n// @ts-expect-error\nexport const one = 1;\n"), []);
}
