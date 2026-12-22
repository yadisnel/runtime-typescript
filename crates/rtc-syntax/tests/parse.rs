//! Parsing of 006 FR-001 and FR-003: TypeScript modules, JSX in `.tsx`, standard decorators, diagnostics with rt's
//! codes, at most 100 of them, invalid UTF-8 at its first byte and the nesting limit.

use rtc_syntax::codes::{INVALID_UTF8, TOO_DEEP};
use rtc_syntax::parse::{FileKind, MAX_ERRORS, PARSER_STACK, Parsed};

/// Parses on a thread with the parser's stack, as the module graph does.
fn parse_file(bytes: &[u8], kind: FileKind) -> Parsed {
    let bytes = bytes.to_vec();
    std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || rtc_syntax::parse::parse_file(&bytes, kind))
        .expect("a parser thread")
        .join()
        .expect("no panic")
}

#[test]
fn a_valid_module_parses_without_diagnostics() {
    let parsed =
        parse_file(b"import { a } from \"./a\";\n@sealed class C { @log m() {} }\nexport const x = a;\n", FileKind::Ts);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.program.expect("a module").body.len(), 3);
}

#[test]
fn jsx_parses_in_tsx_only() {
    let tsx = parse_file(b"const v = <div>{1}</div>;", FileKind::Tsx);
    assert!(tsx.diagnostics.is_empty(), "{:?}", tsx.diagnostics);
    let ts = parse_file(b"const v = <div>{1}</div>;", FileKind::Ts);
    assert!(!ts.diagnostics.is_empty());
}

#[test]
fn a_declaration_file_takes_declarations() {
    let parsed =
        parse_file(b"declare function f(x: number): string;\nexport declare const y: number;\n", FileKind::Dts);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
}

#[test]
fn comments_are_kept_in_order() {
    let parsed = parse_file(b"// one\nconst a = 1; /* two */\n", FileKind::Ts);
    let texts: Vec<&str> = parsed.comments.iter().map(|c| &*c.text).collect();
    assert_eq!(texts, [" one", " two "]);
}

#[test]
fn a_syntax_error_has_its_code_span_and_message() {
    let parsed = parse_file(b"let s = \"open\nlet t = 1;", FileKind::Ts);
    let first = parsed.diagnostics.first().expect("an error");
    assert_eq!(first.code, "syntax::unterminated-string");
    assert_eq!(first.start, 8);
    assert!(!first.message.is_empty());
    assert!(parsed.diagnostics.iter().all(|d| d.code.starts_with("syntax::")));
}

#[test]
fn invalid_utf8_is_reported_at_its_first_byte() {
    let parsed = parse_file(b"let a = 1;\xFF\xFE", FileKind::Ts);
    assert!(parsed.program.is_none());
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!((parsed.diagnostics[0].code, parsed.diagnostics[0].start), (INVALID_UTF8, 10));
    assert!(parsed.diagnostics[0].message.contains("byte 10"));
}

#[test]
fn at_most_one_hundred_errors_are_reported() {
    let src = "let = ;\n".repeat(400);
    let parsed = parse_file(src.as_bytes(), FileKind::Ts);
    assert_eq!(parsed.diagnostics.len(), MAX_ERRORS);
}

#[test]
fn code_nested_too_deep_is_one_diagnostic() {
    let src = format!("let x = {}1{};", "[".repeat(5000), "]".repeat(5000));
    let parsed = parse_file(src.as_bytes(), FileKind::Ts);
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics.first());
    assert_eq!(parsed.diagnostics[0].code, TOO_DEEP);
    assert!(parsed.program.is_none());
}

#[test]
fn a_byte_order_mark_does_not_move_offsets() {
    let plain = parse_file(b"const a = ;", FileKind::Ts);
    let marked = parse_file("\u{feff}const a = ;".as_bytes(), FileKind::Ts);
    assert_eq!(plain.diagnostics, marked.diagnostics);
    assert_eq!(marked.diagnostics.first().expect("an error").start, 10);
}

#[test]
fn parsing_goes_on_after_an_error_that_stops_the_parser() {
    let parsed = parse_file(b"function f() {\n  let = ;\n}\nconst b = ;\nconst c = 1;\n", FileKind::Ts);
    let starts: Vec<u32> = parsed.diagnostics.iter().map(|d| d.start).collect();
    // `let` as a name (recovered), the missing expression after it (which stops SWC), then the one of line 4.
    assert_eq!(starts, [17, 23, 37], "{:?}", parsed.diagnostics);
    assert!(parsed.program.is_none(), "a file with an error that stopped the parser has no module");
}

#[test]
fn an_error_at_the_end_of_the_file_ends_the_parse() {
    let parsed = parse_file(b"const a = (", FileKind::Ts);
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
}

#[test]
fn one_fault_is_one_diagnostic() {
    for src in ["const r = /abc", "1 = 2;"] {
        let parsed = parse_file(src.as_bytes(), FileKind::Ts);
        assert_eq!(parsed.diagnostics.len(), 1, "{src}: {:?}", parsed.diagnostics);
    }
}

#[test]
fn an_error_on_a_blank_last_line_ends_the_parse() {
    let parsed = parse_file(b"const a = (\n\n", FileKind::Ts);
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
}

#[test]
fn an_error_inside_a_generic_arrow_function_is_reported() {
    for source in ["const f = <T,>(a: T) => { break; };", "const f = (a: T) => { break; };"] {
        let parsed = parse_file(source.as_bytes(), FileKind::Ts);
        assert_eq!(parsed.diagnostics.len(), 1, "{source}: {:?}", parsed.diagnostics);
    }
}

#[test]
fn the_text_of_an_element_has_no_comments() {
    let parsed = parse_file(b"const a = <A>// b</A>; // c", FileKind::Tsx);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(parsed.comments.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), [" c"]);
}
