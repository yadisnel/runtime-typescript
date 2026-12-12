//! Inputs the `ts_parser` fuzz target found. A slash followed by a character of several bytes (found by the `ts_parser` fuzz target, 006 T017): the lexer
//! moved its input one byte into that character, which SWC did through an unchecked slice and the copy's checked
//! slice refused with a panic. Each syntax parses the text to an error instead.

use rtc_swc::ast::EsVersion;
use rtc_swc::common::BytePos;
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};

fn errors(src: &str, syntax: Syntax) -> usize {
    let end = BytePos(1 + u32::try_from(src.len()).expect("short"));
    let lexer = Lexer::new(
        syntax,
        EsVersion::latest(),
        StringInput::new(src, BytePos(1), end),
        None,
    );
    let mut parser = Parser::new_from(lexer);
    let result = parser.parse_program();
    usize::from(result.is_err()) + parser.take_errors().len()
}

#[test]
fn a_slash_before_a_multibyte_character_is_an_error_not_a_panic() {
    for src in ["/\u{FFFD}", "a /\u{FFFD}", "/é/", "x = /\u{1F600}"] {
        for syntax in [
            Syntax::Typescript(TsSyntax::default()),
            Syntax::Typescript(TsSyntax {
                tsx: true,
                ..Default::default()
            }),
            Syntax::Es(EsSyntax {
                jsx: true,
                ..Default::default()
            }),
        ] {
            let _ = errors(src, syntax);
        }
    }
    assert!(errors("/\u{FFFD}", Syntax::Typescript(TsSyntax::default())) > 0);
}

/// A `bigint` with a misplaced separator (`5_n`, found by the fuzz target): the digits are read as `num-bigint` reads
/// them, skipping `_`, where the copy's first reader refused them and the lexer's `unwrap` panicked.
#[test]
fn a_bigint_with_a_trailing_separator_is_an_error_not_a_panic() {
    use rtc_swc::ast::BigIntValue;
    assert_eq!(
        BigIntValue::parse_bytes(b"5_", 10).map(|v| v.to_string()),
        Some("5".to_owned())
    );
    assert_eq!(
        BigIntValue::parse_bytes(b"1_000", 10).map(|v| v.to_string()),
        Some("1000".to_owned())
    );
    assert_eq!(
        BigIntValue::parse_bytes(b"-ff", 16).map(|v| v.to_string()),
        Some("-255".to_owned())
    );
    assert_eq!(
        BigIntValue::parse_bytes(b"+7", 10).map(|v| v.to_string()),
        Some("7".to_owned())
    );
    assert_eq!(BigIntValue::parse_bytes(b"++7", 10), None);
    assert_eq!(BigIntValue::parse_bytes(b"_5", 10), None);
    assert_eq!(BigIntValue::parse_bytes(b"12", 2), None);
    assert_eq!(BigIntValue::parse_bytes(&[0xFF], 10), None);
    for src in ["5_n", "0x_1n", "1__0n", "0b1_n"] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

/// `<$:o.gme/` (found by the fuzz target): a JSX member expression on a namespaced name reached `unreachable!` in SWC
/// and in the copy; it is a syntax error now, as in TypeScript.
#[test]
fn a_member_of_a_namespaced_jsx_name_is_an_error_not_a_panic() {
    for src in ["<$:o.gme/\u{98}", "<a:b.c />", "<a:b.c.d></a:b.c.d>"] {
        assert!(
            errors(
                src,
                Syntax::Typescript(TsSyntax {
                    tsx: true,
                    ..Default::default()
                })
            ) > 0,
            "{src}"
        );
        assert!(
            errors(
                src,
                Syntax::Es(EsSyntax {
                    jsx: true,
                    ..Default::default()
                })
            ) > 0,
            "{src}"
        );
    }
}

/// `=======\r/` (found by the fuzz target): after a merge conflict marker the lexer read a regular expression from
/// the marker's start and a debug assertion of SWC stopped it; it is an error, as in SWC's release builds.
#[test]
fn a_slash_after_a_conflict_marker_is_an_error_not_a_panic() {
    for src in [
        "=======\r/",
        "=======\n/x/",
        "<<<<<<< a\n/",
        "r\n=======\n``",
        "r\n=======\n`a${b}`",
    ] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

/// `-ele<(e,%~=>` (found by the fuzz target): an arrow after a parenthesized list of two items tripped SWC's debug
/// assertion that the list has one; it is an error, as in SWC's release builds.
#[test]
fn an_arrow_after_two_items_is_an_error_not_a_panic() {
    for src in ["-ele<(e,%~=>3u5", "f<(a, b=>c", "x<(a,b)=>"] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

/// `!\r` and a template with an invalid escape (found by the fuzz target): the parser read the template a second time
/// after the first read failed, and the value was gone, so SWC, the original included, reached `unreachable!` in
/// release builds too. The value now stays with the token.
#[test]
fn a_template_read_twice_is_an_error_not_a_panic() {
    for src in ["!\r`\\u`", "!\n`\\x`", "-\r`\\u{`"] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

#[test]
fn a_tagged_template_rescanned_into_a_head_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: after `<!--` and `${`, rescanning the tagged template's token turned it into
    // another one, and the parser asserted that it was still a template without substitutions.
    for syntax in [
        Syntax::Typescript(TsSyntax::default()),
        Syntax::Typescript(TsSyntax {
            tsx: true,
            ..Default::default()
        }),
        Syntax::Es(EsSyntax {
            jsx: true,
            ..Default::default()
        }),
    ] {
        let _ = errors("_<!--${\n``", syntax);
    }
}

#[test]
fn import_attributes_without_a_brace_are_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: after `with`, the attributes were parsed as an object from any token.
    for src in [
        "import foo from \"foo.json\" with ~ type: \"json\";",
        "export * from \"a\" with x;",
        "import \"a\" with;",
    ] {
        for syntax in [
            Syntax::Typescript(TsSyntax::default()),
            Syntax::Es(EsSyntax::default()),
        ] {
            assert!(errors(src, syntax) > 0, "{src}");
        }
    }
}

#[test]
fn an_enum_member_key_without_its_bracket_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: the closing bracket of a computed enum member name was asserted.
    for src in [
        "enum br\\u0065ak {[A }",
        "enum E { [\"a\" = 1 }",
        "enum E { [x",
    ] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

#[test]
fn an_enum_member_followed_by_a_last_token_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: the recovery of a missing comma put a comma in place of the end of the file.
    for src in ["enum E { A 1", "enum E { A = 1 x", "enum E { 'a' `"] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
}

#[test]
fn a_type_annotation_in_javascript_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: a JavaScript class field with `: string` reached the TypeScript parser.
    for src in [
        "class C { y\n : string; }",
        "class C { static z: number = 1 }",
    ] {
        assert!(errors(src, Syntax::Es(EsSyntax::default())) > 0, "{src}");
        assert_eq!(
            errors(src, Syntax::Typescript(TsSyntax::default())),
            0,
            "{src}"
        );
    }
}

#[test]
fn import_type_options_without_a_brace_are_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target: after `with:`, the options of an import type were parsed as an object
    // from any token.
    for src in [
        "type V = typeof import(\"vite\", { with: ~ });",
        "type V = import(\"a\", { with: x });",
    ] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
    let well_formed =
        "type V = typeof import(\"vite\", { with: { \"resolution-mode\": \"import\" } });";
    assert_eq!(
        errors(well_formed, Syntax::Typescript(TsSyntax::default())),
        0
    );
}

#[test]
fn constructor_type_parameters_are_reported_even_when_empty() {
    // An empty list `<>` on a constructor passed with no error, and `< <` tripped a debug assertion.
    let ts = || Syntax::Typescript(TsSyntax::default());
    assert_eq!(errors("class C { constructor<>() {} }", ts()), 2);
    assert_eq!(errors("class C { constructor<T>() {} }", ts()), 1);
    assert!(errors("class C { constructor< <T>() {} }", ts()) > 0);
}

#[test]
fn this_names_no_function_or_class_in_typescript_either() {
    // Found by the `ts_parser` fuzz target: `(class this {})` made a name of `this` without reading it, and its span
    // ended before it began; `class this {}` passed with no error.
    for src in [
        "class this {}",
        "(class this {})",
        "function this() {}",
        "(function this() {})",
        "export default class this {}",
    ] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
        assert!(errors(src, Syntax::Es(EsSyntax::default())) > 0, "{src}");
    }
    assert_eq!(
        errors(
            "function f(this: Window) {}",
            Syntax::Typescript(TsSyntax::default())
        ),
        0
    );
}

#[test]
fn an_escaped_name_start_must_be_able_to_start_a_name() {
    // The lexer marked a name as past its first character before reading an escape, so `var 1 = 1` was taken.
    let js = || Syntax::Es(EsSyntax::default());
    for src in ["var \\u0031 = 1;", "var \\u{31}b;", "var \\u0031a = 1;"] {
        assert!(errors(src, js()) > 0, "{src}");
    }
    for src in [
        "var a\\u0031 = 1;",
        "var \\u0061 = 1;",
        "var \u{e9}\\u0031 = 1;",
        "var \\u{61}\\u0031;",
    ] {
        assert_eq!(errors(src, js()), 0, "{src}");
    }
}

#[test]
fn a_dot_missing_after_void_in_a_type_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target in its 24-hour run: the error for `void` read as a type name followed by
    // space spanned from the next token back to the end of `void`, and the span's check refused it.
    for src in [
        "class C {\n  f(): void ..{}] =ww;w this i th { throw \n",
        "let x: void .a;",
        "let x: void  x;",
    ] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
    }
    assert_eq!(
        errors("let x: void;", Syntax::Typescript(TsSyntax::default())),
        0
    );
}

#[test]
fn a_jsx_terminal_after_a_conflict_marker_is_an_error_not_a_panic() {
    // Found by the `module_resolution` fuzz target: after `=======` the next token's span starts at the marker, and
    // the rescan of a JSX `>` from there met `=`, which a debug assertion of the copy refused.
    let tsx = || {
        Syntax::Typescript(TsSyntax {
            tsx: true,
            ..Default::default()
        })
    };
    for src in [
        "<\r=======\r>>",
        "<a\n=======\n>=",
        "<>\n=======\n>>",
        "<a></a\n=======\n>>",
    ] {
        assert!(errors(src, tsx()) > 0, "{src}");
    }
}

#[test]
fn a_for_head_ending_after_using_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target in its 24-hour run: after `for (using` at the end of the file the parser
    // peeked past the last token, which a debug assertion refused.
    for src in ["for (using ", "for (await using", "for (using\n"] {
        assert!(
            errors(src, Syntax::Typescript(TsSyntax::default())) > 0,
            "{src}"
        );
        assert!(errors(src, Syntax::Es(EsSyntax::default())) > 0, "{src}");
    }
    assert_eq!(
        errors(
            "for (using x of []) {}",
            Syntax::Typescript(TsSyntax::default())
        ),
        0
    );
}

#[test]
fn a_keyword_at_the_end_of_the_file_is_an_error_not_a_panic() {
    // Found by the `ts_parser` fuzz target in its 24-hour run: after `import defer` at the end of the file the parser
    // peeked past the last token. Peeking at the end now gives the end again, for every caller.
    let ts = || Syntax::Typescript(TsSyntax::default());
    for src in [
        "import defer ",
        "import defer",
        "import type ",
        "export type ",
        "declare ",
        "abstract ",
        "async ",
        "let ",
        "using ",
        "await using ",
        "accessor ",
        "class C { static ",
        "class C { readonly ",
        "enum ",
        "namespace ",
        "module ",
        "type ",
    ] {
        let _ = errors(src, ts());
        let _ = errors(src, Syntax::Es(EsSyntax::default()));
    }
    assert!(errors("import defer ", ts()) > 0);
}

#[test]
fn an_import_type_cut_by_the_end_of_the_file_is_an_error_not_a_panic() {
    // Found by the ts_parser fuzz target: after `import(` only a comment is left, so the argument's place is the end
    // of the file, which the parser stepped over.
    let src = "J<J<import(// \u{fffd}";
    let syntax = Syntax::Typescript(TsSyntax {
        decorators: true,
        ..Default::default()
    });
    assert!(errors(src, syntax) > 0);
}
