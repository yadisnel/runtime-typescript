//! The type arguments of a JSX element (`<J<...>`) were read in a speculation whose failure was not remembered, so
//! nested elements read them again at every level and the time doubled with each: 828 bytes the `ts_parser` fuzz target
//! found took 94 s in TSX. The failure is now remembered, as the other speculations' are.

use std::time::{Duration, Instant};

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

/// How long a TSX parse of `src` takes.
fn time(src: String) -> Duration {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let start = Instant::now();
            let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
            let syntax = Syntax::Typescript(TsSyntax {
                tsx: true,
                ..Default::default()
            });
            let mut parser = Parser::new_from(Lexer::new(
                syntax,
                EsVersion::latest(),
                StringInput::new(&src, BytePos(1), end),
                None,
            ));
            let _ = parser.parse_program();
            start.elapsed()
        })
        .expect("a parser thread")
        .join()
        .expect("no panic")
}

#[test]
fn nested_jsx_type_arguments_do_not_double_the_time_per_level() {
    // Forty levels at twice the time each would be 2^40 parses; remembered, they take well under a second even in a
    // debug build.
    let elapsed = time("<J<{[".repeat(40));
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
}
