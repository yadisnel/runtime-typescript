//! Where each error is, the depth, and what the reader does when it is asked for another kind of value.

use crate::tree::{read, skip};
use rt_std_json::{Index, Kind, MAX_DEPTH, Problem, Reader, SyntaxError};

fn error(text: &[u8]) -> (Problem, usize) {
    let e = read(text).expect_err("not JSON");
    assert_eq!(skip(text), Err(e), "{text:?}");
    (e.problem, e.at)
}

#[test]
fn each_error_has_its_place() {
    for (text, problem, at) in [
        ("", Problem::End, 0),
        ("  ", Problem::End, 2),
        ("[1, 2", Problem::End, 5),
        ("[1,", Problem::End, 3),
        (r#"{"a""#, Problem::End, 4),
        (r#"{"a":"#, Problem::End, 5),
        ("[1 2]", Problem::Unexpected, 3),
        ("[1,]", Problem::Unexpected, 3),
        ("[,1]", Problem::Unexpected, 1),
        ("[1}", Problem::Unexpected, 2),
        (r#"{"a":1,}"#, Problem::Unexpected, 7),
        (r#"{"a" 1}"#, Problem::Unexpected, 5),
        ("{a:1}", Problem::Unexpected, 1),
        ("{1:1}", Problem::Unexpected, 1),
        ("[nul]", Problem::Unexpected, 1),
        ("[nullx]", Problem::Unexpected, 1),
        ("[trux]", Problem::Unexpected, 1),
        ("[\u{e9}]", Problem::Unexpected, 1),
        ("[\u{0}]", Problem::Unexpected, 1),
        ("[01]", Problem::Number, 1),
        ("[1x]", Problem::Number, 1),
        ("[-]", Problem::Number, 1),
        ("[1] 2", Problem::Trailing, 4),
        ("1 \"", Problem::Trailing, 2),
        (r#"["a\qb"]"#, Problem::Escape, 3),
        (r#"{"\u12":1}"#, Problem::Escape, 2),
        (r#"["abc"#, Problem::OpenString, 1),
        (r#"["abc\"]"#, Problem::OpenString, 1),
        ("[\"a\nb\"]", Problem::Control, 3),
        // The first error of the text is the one that is told.
        ("[1 2, \"a\nb\"]", Problem::Unexpected, 3),
        ("[1 2, \"abc", Problem::Unexpected, 3),
    ] {
        assert_eq!(error(text.as_bytes()), (problem, at), "{text:?}");
    }
    assert_eq!(error(b"[\"\xff\"]"), (Problem::Utf8, 2));
}

#[test]
fn an_error_in_every_place_of_a_block() {
    for before in 0..200 {
        let spaces = " ".repeat(before);
        assert_eq!(error(format!("[{spaces}\"ab\tc\"]").as_bytes()), (Problem::Control, before + 4));
        assert_eq!(error(format!("[{spaces}\"\\\\\\\"]").as_bytes()), (Problem::OpenString, before + 1));
        assert_eq!(error(format!("[{spaces}truefalse]").as_bytes()), (Problem::Unexpected, before + 1));
    }
}

#[test]
fn values_nest_512_levels() {
    for (open, close) in [("[", "]"), (r#"{"a":"#, "}")] {
        let nested = |n: usize| format!("{}1{}", open.repeat(n), close.repeat(n));
        assert!(read(nested(MAX_DEPTH).as_bytes()).is_ok());
        assert_eq!(skip(nested(MAX_DEPTH).as_bytes()), Ok(()));
        assert_eq!(error(nested(MAX_DEPTH + 1).as_bytes()), (Problem::Depth, MAX_DEPTH * open.len()));
    }
}

#[test]
fn codes_and_messages() {
    let codes = [
        (Problem::Utf8, "ERR_JSON_UTF8"),
        (Problem::Depth, "ERR_JSON_DEPTH"),
        (Problem::TooLong, "ERR_JSON_SYNTAX"),
        (Problem::End, "ERR_JSON_SYNTAX"),
        (Problem::Unexpected, "ERR_JSON_SYNTAX"),
        (Problem::OpenString, "ERR_JSON_SYNTAX"),
        (Problem::Control, "ERR_JSON_SYNTAX"),
        (Problem::Escape, "ERR_JSON_SYNTAX"),
        (Problem::Number, "ERR_JSON_SYNTAX"),
        (Problem::Trailing, "ERR_JSON_SYNTAX"),
    ];
    let messages: std::collections::BTreeSet<String> = codes.iter().map(|(p, _)| p.to_string()).collect();
    assert_eq!(messages.len(), codes.len());
    assert!(codes.iter().all(|(p, code)| p.code() == *code));
    assert_eq!(read(b"[1 2]").expect_err("not JSON").to_string(), "unexpected character (byte 3)");
}

#[test]
fn lines_and_columns_count_as_an_editor() {
    let place = |text: &str| {
        let e = read(text.as_bytes()).expect_err("not JSON");
        e.line_and_column(text.as_bytes())
    };
    assert_eq!(place("?"), (1, 1));
    assert_eq!(place("[1,\n  ?"), (2, 3));
    assert_eq!(place("[1,\r\n\r\n?"), (3, 1));
    assert_eq!(place("[1,\r?"), (2, 1));
    // One unit for the letter, two for the face.
    assert_eq!(place("[\"\u{e9}\u{20ac}\u{1f600}\" ?"), (1, 9));
    let past = SyntaxError { problem: Problem::End, at: 99 };
    assert_eq!(past.line_and_column(b"ab"), (1, 3));
}

#[test]
fn a_value_of_another_kind_stays_where_it_is() {
    let text = br#"{"a":[null,true,1,"s"]}"#;
    let index = Index::new(text).expect("an index");
    let mut r = Reader::new(text, &index);
    let unexpected = |at| SyntaxError { problem: Problem::Unexpected, at };
    assert_eq!(r.array(), Err(unexpected(0)));
    assert_eq!(r.object(), Ok(()));
    assert_eq!(r.key().expect("a key").as_deref(), Some(&b"a"[..]));
    assert_eq!(r.object(), Err(unexpected(5)));
    assert_eq!(r.array(), Ok(()));
    for (kind, at) in [(Kind::Null, 6), (Kind::Boolean, 11), (Kind::Number, 16), (Kind::String, 18)] {
        assert_eq!((r.element(), r.position(), r.kind()), (Ok(true), at, Ok(kind)));
        if kind != Kind::Null {
            assert_eq!(r.null(), Err(unexpected(at)));
        }
        if kind != Kind::Boolean {
            assert_eq!(r.boolean(), Err(unexpected(at)));
        }
        if kind != Kind::Number {
            assert_eq!(r.number(), Err(unexpected(at)));
        }
        if kind != Kind::String {
            assert_eq!(r.string(), Err(unexpected(at)));
        }
        r.skip().expect("a value");
    }
    assert_eq!((r.element(), r.key(), r.finish()), (Ok(false), Ok(None), Ok(())));
}
