use super::*;

/// A snapshot written over several lines, without the line breaks that frame it.
fn snap(text: &str) -> &str {
    text.strip_prefix('\n')
        .map_or(text, |inner| inner.strip_suffix('\n').unwrap_or(inner))
}

/// A value as its snapshots show it.
fn debug(value: &impl core::fmt::Debug) -> alloc::string::String {
    alloc::format!("{value:#?}\n")
}

#[test]
fn test_lex_ascii_char() {
    let cases = [(
        ".trailing",
        snap(
            r#"
Token {
    kind: Dot,
    span: 0..1,
}

"#,
        ),
        snap("trailing"),
    )];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_ascii_char(&mut stream, TokenKind::Dot);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_whitespace() {
    let cases = [
        (
            " ",
            snap(
                r#"
Token {
    kind: Whitespace,
    span: 0..1,
}

"#,
            ),
            snap(""),
        ),
        (
            " \t  \t  \t ",
            snap(
                r#"
Token {
    kind: Whitespace,
    span: 0..9,
}

"#,
            ),
            snap(""),
        ),
        (
            " \n",
            snap(
                r#"
Token {
    kind: Whitespace,
    span: 0..1,
}

"#,
            ),
            snap(
                r#"


"#,
            ),
        ),
        (
            " #",
            snap(
                r#"
Token {
    kind: Whitespace,
    span: 0..1,
}

"#,
            ),
            snap("#"),
        ),
        (
            " a",
            snap(
                r#"
Token {
    kind: Whitespace,
    span: 0..1,
}

"#,
            ),
            snap("a"),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_whitespace(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_comment() {
    let cases = [
        (
            "#",
            snap(
                r#"
Token {
    kind: Comment,
    span: 0..1,
}

"#,
            ),
            snap(""),
        ),
        (
            "# content",
            snap(
                r#"
Token {
    kind: Comment,
    span: 0..9,
}

"#,
            ),
            snap(""),
        ),
        (
            "# content \ntrailing",
            snap(
                r#"
Token {
    kind: Comment,
    span: 0..10,
}

"#,
            ),
            snap(
                r#"

trailing
"#,
            ),
        ),
        (
            "# content \r\ntrailing",
            snap(
                r#"
Token {
    kind: Comment,
    span: 0..10,
}

"#,
            ),
            "\r\ntrailing",
        ),
        (
            "# content \0continue",
            snap(
                r#"
Token {
    kind: Comment,
    span: 0..19,
}

"#,
            ),
            snap(""),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_comment(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_crlf() {
    let cases = [
        (
            "\r\ntrailing",
            snap(
                r#"
Token {
    kind: Newline,
    span: 0..2,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "\rtrailing",
            snap(
                r#"
Token {
    kind: Newline,
    span: 0..1,
}

"#,
            ),
            snap("trailing"),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_crlf(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_literal_string() {
    let cases = [
        (
            "''",
            snap(
                r#"
Token {
    kind: LiteralString,
    span: 0..2,
}

"#,
            ),
            snap(""),
        ),
        (
            "''trailing",
            snap(
                r#"
Token {
    kind: LiteralString,
    span: 0..2,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'content'trailing",
            snap(
                r#"
Token {
    kind: LiteralString,
    span: 0..9,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'content",
            snap(
                r#"
Token {
    kind: LiteralString,
    span: 0..8,
}

"#,
            ),
            snap(""),
        ),
        (
            "'content\ntrailing",
            snap(
                r#"
Token {
    kind: LiteralString,
    span: 0..8,
}

"#,
            ),
            snap(
                r#"

trailing
"#,
            ),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_literal_string(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_ml_literal_string() {
    let cases = [
        (
            "''''''",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..6,
}

"#,
            ),
            snap(""),
        ),
        (
            "''''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..6,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'''content'''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..13,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'''content",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..10,
}

"#,
            ),
            snap(""),
        ),
        (
            "'''content'",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..11,
}

"#,
            ),
            snap(""),
        ),
        (
            "'''content''",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..12,
}

"#,
            ),
            snap(""),
        ),
        (
            "'''content\ntrailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..19,
}

"#,
            ),
            snap(""),
        ),
        (
            "'''''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..7,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "''''''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..8,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'''''''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..8,
}

"#,
            ),
            snap("'trailing"),
        ),
        (
            "'''''content''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..16,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'''''content'''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..17,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            "'''''content''''''trailing",
            snap(
                r#"
Token {
    kind: MlLiteralString,
    span: 0..17,
}

"#,
            ),
            snap("'trailing"),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_ml_literal_string(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_basic_string() {
    let cases = [
        (
            r#""""#,
            snap(
                r#"
Token {
    kind: BasicString,
    span: 0..2,
}

"#,
            ),
            snap(""),
        ),
        (
            r#"""trailing"#,
            snap(
                r#"
Token {
    kind: BasicString,
    span: 0..2,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            r#""content"trailing"#,
            snap(
                r#"
Token {
    kind: BasicString,
    span: 0..9,
}

"#,
            ),
            snap("trailing"),
        ),
        (
            r#""content"#,
            snap(
                r#"
Token {
    kind: BasicString,
    span: 0..8,
}

"#,
            ),
            snap(""),
        ),
        (
            r#""content\ntrailing"#,
            snap(
                r#"
Token {
    kind: BasicString,
    span: 0..18,
}

"#,
            ),
            snap(""),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_basic_string(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[test]
fn test_lex_atom() {
    let cases = [
        (
            "hello",
            snap(
                r#"
Token {
    kind: Atom,
    span: 0..5,
}

"#,
            ),
            snap(""),
        ),
        (
            "hello = world",
            snap(
                r#"
Token {
    kind: Atom,
    span: 0..5,
}

"#,
            ),
            snap(" = world"),
        ),
        (
            "1.100e100 ]",
            snap(
                r#"
Token {
    kind: Atom,
    span: 0..1,
}

"#,
            ),
            snap(".100e100 ]"),
        ),
        (
            "a.b.c = 5",
            snap(
                r#"
Token {
    kind: Atom,
    span: 0..1,
}

"#,
            ),
            snap(".b.c = 5"),
        ),
        (
            "true ]",
            snap(
                r#"
Token {
    kind: Atom,
    span: 0..4,
}

"#,
            ),
            snap(" ]"),
        ),
    ];
    for (stream, expected_tokens, expected_stream) in cases {
        dbg!(stream);
        let mut stream = Stream::new(stream);
        let actual_tokens = lex_atom(&mut stream);
        assert_eq!(debug(&actual_tokens), expected_tokens);
        let stream = *stream;
        assert_eq!(stream, expected_stream);
    }
}

#[track_caller]
fn t(input: &str, expected: &str) {
    let source = crate::Source::new(input);
    let actual = source.lex().into_vec();
    assert_eq!(debug(&actual), expected);

    if !actual.is_empty() {
        let spans = actual.iter().map(|t| t.span()).collect::<Vec<_>>();
        assert_eq!(spans.first().unwrap().start(), 0);
        assert_eq!(spans.last().unwrap().end(), input.len());
        for i in 0..(spans.len() - 1) {
            let current = &spans[i];
            let next = &spans[i + 1];
            assert_eq!(current.end(), next.start());
        }
    }
}

#[test]
fn literal_strings() {
    t(
        "''",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        "''''''",
        snap(
            r#"
[
    Token {
        kind: MlLiteralString,
        span: 0..6,
    },
    Token {
        kind: Eof,
        span: 6..6,
    },
]

"#,
        ),
    );
    t(
        "'''\n'''",
        snap(
            r#"
[
    Token {
        kind: MlLiteralString,
        span: 0..7,
    },
    Token {
        kind: Eof,
        span: 7..7,
    },
]

"#,
        ),
    );
    t(
        "'a'",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "'\"a'",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        "''''a'''",
        snap(
            r#"
[
    Token {
        kind: MlLiteralString,
        span: 0..8,
    },
    Token {
        kind: Eof,
        span: 8..8,
    },
]

"#,
        ),
    );
    t(
        "'''\n'a\n'''",
        snap(
            r#"
[
    Token {
        kind: MlLiteralString,
        span: 0..10,
    },
    Token {
        kind: Eof,
        span: 10..10,
    },
]

"#,
        ),
    );
    t(
        "'''a\n'a\r\n'''",
        snap(
            r#"
[
    Token {
        kind: MlLiteralString,
        span: 0..12,
    },
    Token {
        kind: Eof,
        span: 12..12,
    },
]

"#,
        ),
    );
}

#[test]
fn basic_strings() {
    t(
        r#""""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        r#""""""""#,
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..6,
    },
    Token {
        kind: Eof,
        span: 6..6,
    },
]

"#,
        ),
    );
    t(
        r#""a""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        r#""""a""""#,
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..7,
    },
    Token {
        kind: Eof,
        span: 7..7,
    },
]

"#,
        ),
    );
    t(
        r#""\t""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        r#""\u0000""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..8,
    },
    Token {
        kind: Eof,
        span: 8..8,
    },
]

"#,
        ),
    );
    t(
        r#""\U00000000""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..12,
    },
    Token {
        kind: Eof,
        span: 12..12,
    },
]

"#,
        ),
    );
    t(
        r#""\U000A0000""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..12,
    },
    Token {
        kind: Eof,
        span: 12..12,
    },
]

"#,
        ),
    );
    t(
        r#""\\t""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..5,
    },
    Token {
        kind: Eof,
        span: 5..5,
    },
]

"#,
        ),
    );
    t(
        "\"\t\"",
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "\"\"\"\n\t\"\"\"",
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..8,
    },
    Token {
        kind: Eof,
        span: 8..8,
    },
]

"#,
        ),
    );
    t(
        "\"\"\"\\\n\"\"\"",
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..8,
    },
    Token {
        kind: Eof,
        span: 8..8,
    },
]

"#,
        ),
    );
    t(
        "\"\"\"\\\n     \t   \t  \\\r\n  \t \n  \t \r\n\"\"\"",
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..34,
    },
    Token {
        kind: Eof,
        span: 34..34,
    },
]

"#,
        ),
    );
    t(
        r#""\r""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        r#""\n""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        r#""\b""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        r#""a\fa""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..6,
    },
    Token {
        kind: Eof,
        span: 6..6,
    },
]

"#,
        ),
    );
    t(
        r#""\"a""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..5,
    },
    Token {
        kind: Eof,
        span: 5..5,
    },
]

"#,
        ),
    );
    t(
        "\"\"\"\na\"\"\"",
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..8,
    },
    Token {
        kind: Eof,
        span: 8..8,
    },
]

"#,
        ),
    );
    t(
        "\"\"\"\n\"\"\"",
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..7,
    },
    Token {
        kind: Eof,
        span: 7..7,
    },
]

"#,
        ),
    );
    t(
        r#""""a\"""b""""#,
        snap(
            r#"
[
    Token {
        kind: MlBasicString,
        span: 0..12,
    },
    Token {
        kind: Eof,
        span: 12..12,
    },
]

"#,
        ),
    );
    t(
        r#""\a"#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "\"\\\n",
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..2,
    },
    Token {
        kind: Newline,
        span: 2..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "\"\\\r\n",
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..3,
    },
    Token {
        kind: Newline,
        span: 3..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        "\"\\",
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        "\"\u{0}",
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        r#""\U00""#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..6,
    },
    Token {
        kind: Eof,
        span: 6..6,
    },
]

"#,
        ),
    );
    t(
        r#""\U00"#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..5,
    },
    Token {
        kind: Eof,
        span: 5..5,
    },
]

"#,
        ),
    );
    t(
        r#""\uD800"#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..7,
    },
    Token {
        kind: Eof,
        span: 7..7,
    },
]

"#,
        ),
    );
    t(
        r#""\UFFFFFFFF"#,
        snap(
            r#"
[
    Token {
        kind: BasicString,
        span: 0..11,
    },
    Token {
        kind: Eof,
        span: 11..11,
    },
]

"#,
        ),
    );
}

#[test]
fn keylike() {
    t(
        "foo",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "0bar",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        "bar0",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        "1234",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..4,
    },
    Token {
        kind: Eof,
        span: 4..4,
    },
]

"#,
        ),
    );
    t(
        "a-b",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "a_B",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "-_-",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
    t(
        "___",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );
}

#[test]
fn all() {
    t(
        " a ",
        snap(
            r#"
[
    Token {
        kind: Whitespace,
        span: 0..1,
    },
    Token {
        kind: Atom,
        span: 1..2,
    },
    Token {
        kind: Whitespace,
        span: 2..3,
    },
    Token {
        kind: Eof,
        span: 3..3,
    },
]

"#,
        ),
    );

    t(
        " a\t [[]] \t [] {} , . =\n# foo \r\n#foo \n ",
        snap(
            r#"
[
    Token {
        kind: Whitespace,
        span: 0..1,
    },
    Token {
        kind: Atom,
        span: 1..2,
    },
    Token {
        kind: Whitespace,
        span: 2..4,
    },
    Token {
        kind: LeftSquareBracket,
        span: 4..5,
    },
    Token {
        kind: LeftSquareBracket,
        span: 5..6,
    },
    Token {
        kind: RightSquareBracket,
        span: 6..7,
    },
    Token {
        kind: RightSquareBracket,
        span: 7..8,
    },
    Token {
        kind: Whitespace,
        span: 8..11,
    },
    Token {
        kind: LeftSquareBracket,
        span: 11..12,
    },
    Token {
        kind: RightSquareBracket,
        span: 12..13,
    },
    Token {
        kind: Whitespace,
        span: 13..14,
    },
    Token {
        kind: LeftCurlyBracket,
        span: 14..15,
    },
    Token {
        kind: RightCurlyBracket,
        span: 15..16,
    },
    Token {
        kind: Whitespace,
        span: 16..17,
    },
    Token {
        kind: Comma,
        span: 17..18,
    },
    Token {
        kind: Whitespace,
        span: 18..19,
    },
    Token {
        kind: Dot,
        span: 19..20,
    },
    Token {
        kind: Whitespace,
        span: 20..21,
    },
    Token {
        kind: Equals,
        span: 21..22,
    },
    Token {
        kind: Newline,
        span: 22..23,
    },
    Token {
        kind: Comment,
        span: 23..29,
    },
    Token {
        kind: Newline,
        span: 29..31,
    },
    Token {
        kind: Comment,
        span: 31..36,
    },
    Token {
        kind: Newline,
        span: 36..37,
    },
    Token {
        kind: Whitespace,
        span: 37..38,
    },
    Token {
        kind: Eof,
        span: 38..38,
    },
]

"#,
        ),
    );
}

#[test]
fn bare_cr_bad() {
    t(
        "\r",
        snap(
            r#"
[
    Token {
        kind: Newline,
        span: 0..1,
    },
    Token {
        kind: Eof,
        span: 1..1,
    },
]

"#,
        ),
    );
    t(
        "'\n",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..1,
    },
    Token {
        kind: Newline,
        span: 1..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        "'\u{0}",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
    t(
        "'",
        snap(
            r#"
[
    Token {
        kind: LiteralString,
        span: 0..1,
    },
    Token {
        kind: Eof,
        span: 1..1,
    },
]

"#,
        ),
    );
    t(
        "\u{0}",
        snap(
            r#"
[
    Token {
        kind: Atom,
        span: 0..1,
    },
    Token {
        kind: Eof,
        span: 1..1,
    },
]

"#,
        ),
    );
}

#[test]
fn bad_comment() {
    t(
        "#\u{0}",
        snap(
            r#"
[
    Token {
        kind: Comment,
        span: 0..2,
    },
    Token {
        kind: Eof,
        span: 2..2,
    },
]

"#,
        ),
    );
}
