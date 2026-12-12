//! The nesting limit of 006 FR-003: code nested up to `MAX_DEPTH` levels parses, and one level more is
//! `SyntaxError::TooDeep` instead of a recursion that would overflow the parser's 256 MiB stack, for expressions,
//! statements, types, JSX elements and prefix operators.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::parser::error::SyntaxError;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{MAX_DEPTH, Parser, StringInput, Syntax, TsSyntax};

const STACK: usize = 256 << 20;

/// Whether `src` parses, and whether a `TooDeep` error came out of it.
fn parse(src: String, tsx: bool) -> (bool, bool) {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
            let syntax = Syntax::Typescript(TsSyntax {
                tsx,
                ..Default::default()
            });
            let lexer = Lexer::new(
                syntax,
                EsVersion::latest(),
                StringInput::new(&src, BytePos(1), end),
                None,
            );
            let mut parser = Parser::new_from(lexer);
            let result = parser.parse_module();
            let errors = parser.take_errors();
            let too_deep = |e: &rtc_swc::parser::error::Error| {
                matches!(e.clone().into_kind(), SyntaxError::TooDeep)
            };
            let deep = result.as_ref().err().is_some_and(too_deep) || errors.iter().any(too_deep);
            assert_eq!(
                deep,
                parser.too_deep().is_some(),
                "the error and the parser agree"
            );
            (result.is_ok() && errors.is_empty(), deep)
        })
        .expect("a parser thread")
        .join()
        .expect("no stack overflow")
}

/// The source with `levels` levels of each kind of nesting.
fn nested(kind: &str, levels: usize) -> String {
    match kind {
        "parens" => format!("let x = {}1{};", "(".repeat(levels), ")".repeat(levels)),
        "blocks" => format!("{}{}", "{".repeat(levels), "}".repeat(levels)),
        "types" => format!(
            "let x: {}number{};",
            "Array<".repeat(levels),
            ">".repeat(levels)
        ),
        "jsx" => format!("let x = {}{};", "<a>".repeat(levels), "</a>".repeat(levels)),
        _ => format!("let x = {}y;", "!".repeat(levels)),
    }
}

#[test]
fn nesting_up_to_the_limit_parses_and_one_more_level_is_too_deep() {
    let limit = usize::try_from(MAX_DEPTH).expect("small");
    for kind in ["parens", "blocks", "types", "jsx", "bang"] {
        let tsx = kind == "jsx";
        // A statement and a declaration take levels of their own, so the deepest that parses is a little under.
        assert_eq!(
            parse(nested(kind, limit - 10), tsx),
            (true, false),
            "{kind} under the limit"
        );
        let (ok, deep) = parse(nested(kind, limit + 1), tsx);
        assert!(!ok && deep, "{kind} past the limit");
    }
}

#[test]
fn a_very_deep_input_stops_at_the_limit() {
    let (ok, deep) = parse(nested("parens", 100_000), false);
    assert!(!ok && deep);
}

#[test]
fn spans_stay_in_order_after_the_limit_inside_a_speculation() {
    // Found by the `ts_parser` fuzz target: the limit was reached inside a speculative parse of TSX, the parser went
    // back, and the errors that followed carried the span of that later place, so a binary expression built from one
    // of them ended before it started and a debug assertion stopped the parser.
    let src = String::from_utf8_lossy(include_bytes!(
        "../../../fuzz/regressions/ts_parser/e884c0099cf80122"
    ))
    .into_owned();
    for tsx in [false, true] {
        let (ok, deep) = parse(src.clone(), tsx);
        assert!(!ok && deep, "tsx {tsx}");
    }
}
