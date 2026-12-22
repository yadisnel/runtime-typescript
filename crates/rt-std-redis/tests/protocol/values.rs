//! The values of RESP3. The examples are those of its specification.

use rt_std_redis::resp3::{Decoder, Error, ServerError, Value, encode};

use crate::{Numbers, text};

fn all(decoder: &mut Decoder) -> Result<Vec<Value>, Error> {
    std::iter::from_fn(|| decoder.next_value().transpose()).collect()
}

fn read(bytes: &[u8]) -> Result<Vec<Value>, Error> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes);
    all(&mut decoder)
}

fn one(bytes: &str) -> Value {
    let mut values = read(bytes.as_bytes()).expect("values");
    assert_eq!(values.len(), 1, "{bytes:?}");
    values.remove(0)
}

fn error(code: &str, message: &str) -> Value {
    Value::Error(ServerError { code: code.into(), message: message.into() })
}

#[test]
fn each_type_has_its_value() {
    for (bytes, value) in [
        ("$11\r\nhello world\r\n", text("hello world")),
        ("$0\r\n\r\n", text("")),
        ("$2\r\n\r\n\r\n", text("\r\n")),
        ("+hello world\r\n", text("hello world")),
        ("-ERR this is the error description\r\n", error("ERR", "ERR this is the error description")),
        ("!21\r\nSYNTAX invalid syntax\r\n", error("SYNTAX", "SYNTAX invalid syntax")),
        (":1234\r\n", Value::Integer(1234)),
        (":-9223372036854775808\r\n", Value::Integer(i64::MIN)),
        (":+7\r\n", Value::Integer(7)),
        ("_\r\n", Value::Null),
        ("$-1\r\n", Value::Null),
        ("*-1\r\n", Value::Null),
        (",1.23\r\n", Value::Double(1.23)),
        (",10\r\n", Value::Double(10.0)),
        (",-1.5E-3\r\n", Value::Double(-0.0015)),
        (",inf\r\n", Value::Double(f64::INFINITY)),
        (",-inf\r\n", Value::Double(f64::NEG_INFINITY)),
        ("#t\r\n", Value::Boolean(true)),
        ("#f\r\n", Value::Boolean(false)),
        ("=15\r\ntxt:Some string\r\n", Value::Verbatim(*b"txt", b"Some string".to_vec())),
        (
            "(3492890328409238509324850943850943825024385\r\n",
            Value::BigNumber("3492890328409238509324850943850943825024385".into()),
        ),
        ("(-12\r\n", Value::BigNumber("-12".into())),
        ("*3\r\n:1\r\n:2\r\n:3\r\n", Value::Array(vec![Value::Integer(1), Value::Integer(2), Value::Integer(3)])),
        ("*0\r\n", Value::Array(vec![])),
        ("~2\r\n+a\r\n#t\r\n", Value::Set(vec![text("a"), Value::Boolean(true)])),
        ("%1\r\n+first\r\n:1\r\n", Value::Map(vec![(text("first"), Value::Integer(1))])),
        (">2\r\n+message\r\n+a\r\n", Value::Push(vec![text("message"), text("a")])),
        ("$?\r\n;4\r\nHell\r\n;5\r\no wor\r\n;1\r\nd\r\n;0\r\n", text("Hello word")),
        (
            "*?\r\n:1\r\n*?\r\n.\r\n:3\r\n.\r\n",
            Value::Array(vec![Value::Integer(1), Value::Array(vec![]), Value::Integer(3)]),
        ),
        ("%?\r\n+a\r\n:1\r\n.\r\n", Value::Map(vec![(text("a"), Value::Integer(1))])),
        ("*2\r\n*0\r\n%0\r\n", Value::Array(vec![Value::Array(vec![]), Value::Map(vec![])])),
    ] {
        assert_eq!(one(bytes), value, "{bytes:?}");
    }
    assert!(matches!(one(",nan\r\n"), Value::Double(number) if number.is_nan()));
}

#[test]
fn the_facts_about_a_value_are_left_out() {
    let numbers = Value::Array(vec![Value::Integer(1), Value::Integer(3)]);
    assert_eq!(one("|1\r\n+popularity\r\n%1\r\n+a\r\n,0.1\r\n*2\r\n:1\r\n:3\r\n"), numbers);
    assert_eq!(one("*2\r\n:1\r\n|1\r\n+ttl\r\n:3600\r\n:3\r\n"), numbers, "they do not count as an element");
    assert_eq!(one("|0\r\n*2\r\n:1\r\n:3\r\n"), numbers);
}

#[test]
fn bytes_of_another_form_are_an_error() {
    for bytes in [
        "\r\n",
        "?\r\n",
        "hello\r\n",
        ":\r\n",
        ":1a\r\n",
        ":9223372036854775808\r\n",
        ",infinity\r\n",
        ",\r\n",
        ",1x\r\n",
        "(\r\n",
        "(-\r\n",
        "(1.5\r\n",
        "#x\r\n",
        "_x\r\n",
        "$-2\r\n",
        "$+1\r\n",
        "$\r\n",
        "$1\r\nab\r\n",
        "$1\r\nabc",
        "=3\r\ntxt\r\n",
        "=4\r\ntxtx\r\n",
        "!-1\r\n",
        "*x\r\n",
        "~-1\r\n",
        ":1\n",
        "+a\rb\r\n",
        ".\r\n",
        "*1\r\n.\r\n",
        "%?\r\n+a\r\n.\r\n",
        ">?\r\n",
        "|?\r\n",
        "$?\r\n+a\r\n",
        "$?\r\n;x\r\n",
        "*1\r\n>1\r\n+a\r\n",
        ";1\r\n",
    ] {
        assert_eq!(read(bytes.as_bytes()), Err(Error::Malformed), "{bytes:?}");
    }
}

#[test]
fn a_reply_has_a_limit_of_depth_and_of_length() {
    let nested = |depth| [b"*1\r\n".repeat(depth), b":1\r\n".to_vec()].concat();
    assert_eq!(read(&nested(128)).map(|values| values.len()), Ok(1));
    assert_eq!(read(&nested(129)), Err(Error::TooDeep));

    let limited = |bytes: &[u8]| {
        let mut decoder = Decoder::new(30);
        decoder.feed(bytes);
        all(&mut decoder).map(|values| values.len())
    };
    // The length of each reply counts, and not that of all of them.
    assert_eq!(limited(&b"$23\r\n12345678901234567890123\r\n".repeat(3)), Ok(3));
    for bytes in [
        "$24\r\n",
        "$18446744073709551615\r\n",
        "$99999999999999999999\r\n",
        "*11\r\n",
        "%9223372036854775808\r\n",
        "%6\r\n",
        "*2\r\n$10\r\n1234567890\r\n$10\r\n",
        "+1234567890123456789012345678901",
        "$?\r\n;20\r\n12345678901234567890\r\n;2\r\n",
    ] {
        assert_eq!(limited(bytes.as_bytes()), Err(Error::TooLong), "{bytes:?}");
    }
    let line = [b"+".to_vec(), vec![b'a'; 64 * 1024]].concat();
    assert_eq!(read(&line), Err(Error::TooLong));
}

/// A value and its bytes.
fn generated(numbers: &mut Numbers, depth: usize) -> (Value, Vec<u8>) {
    let content: String = (0..numbers.below(40)).map(|_| ['a', '\r', '\n', 'ñ', '$'][numbers.below(5)]).collect();
    let bytes = |first: &str, length: usize| format!("{first}{length}\r\n{content}\r\n").into_bytes();
    match numbers.below(if depth == 0 { 5 } else { 9 }) {
        0 => (Value::Null, b"_\r\n".to_vec()),
        1 => (text(&content), bytes("$", content.len())),
        2 => (Value::Integer(-5), b":-5\r\n".to_vec()),
        3 => (Value::Double(0.25), b",0.25\r\n".to_vec()),
        4 => (
            Value::Verbatim(*b"mkd", content.clone().into()),
            format!("={}\r\nmkd:{content}\r\n", content.len() + 4).into(),
        ),
        kind => {
            let count = numbers.below(4) * 2;
            let (items, bytes): (Vec<Value>, Vec<Vec<u8>>) = (0..count).map(|_| generated(numbers, depth - 1)).unzip();
            let marked = kind == 8;
            let head = |first: char, count: usize| {
                if marked { format!("{first}?\r\n") } else { format!("{first}{count}\r\n") }
            };
            let end = if marked { ".\r\n" } else { "" };
            let (value, head) = if kind == 5 {
                (Value::Set(items), head('~', count))
            } else if kind == 6 {
                (Value::Array(items), head('*', count))
            } else {
                let mut items = items.into_iter();
                let pairs = std::iter::from_fn(|| Some((items.next()?, items.next()?))).collect();
                (Value::Map(pairs), head('%', count / 2))
            };
            (value, [head.into_bytes(), bytes.concat(), end.into()].concat())
        }
    }
}

#[test]
fn the_values_are_the_same_in_pieces_of_any_length() {
    let mut numbers = Numbers(1);
    for _ in 0..300 {
        let (values, bytes): (Vec<Value>, Vec<Vec<u8>>) = (0..5).map(|_| generated(&mut numbers, 3)).unzip();
        let bytes = bytes.concat();
        assert_eq!(read(&bytes).as_ref(), Ok(&values));
        let mut decoder = Decoder::default();
        let mut found = Vec::new();
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            let (piece, after) = rest.split_at((1 + numbers.below(12)).min(rest.len()));
            decoder.feed(piece);
            found.extend(all(&mut decoder).expect("values"));
            rest = after;
        }
        assert_eq!(found, values);
    }
}

#[test]
fn a_damaged_reply_never_panics() {
    let mut numbers = Numbers(7);
    for _ in 0..3000 {
        let mut bytes = generated(&mut numbers, 3).1;
        let at = numbers.below(bytes.len());
        bytes[at] = b"0159-?*$%;.\r\n"[numbers.below(13)];
        let _ = read(&bytes);
        let _ = read(&bytes[..at]);
    }
}

#[test]
fn a_command_is_an_array_of_strings() {
    let mut out = b"x".to_vec();
    encode(&[b"SET", b"k", b"a\r\nb", b""], &mut out);
    assert_eq!(out, b"x*4\r\n$3\r\nSET\r\n$1\r\nk\r\n$4\r\na\r\nb\r\n$0\r\n\r\n");
}

#[test]
fn a_value_gives_its_content() {
    assert_eq!((text("a").as_str(), text("a").as_array()), (Some("a"), None));
    assert_eq!(Value::Verbatim(*b"txt", b"b".to_vec()).as_bytes(), Some(&b"b"[..]));
    assert_eq!((Value::Text(vec![0xff]).as_str(), Value::Null.as_bytes()), (None, None));
    assert_eq!(Value::Set(vec![Value::Null]).as_array(), Some(&[Value::Null][..]));
}

#[test]
fn every_error_has_its_text() {
    for (error, text) in [
        (Error::Malformed, "bytes that are not RESP3"),
        (Error::TooDeep, "too many values inside one another"),
        (Error::TooLong, "a reply longer than the limit"),
        (Error::Unasked, "a reply that no command asked for"),
    ] {
        assert_eq!(error.to_string(), format!("the server sent {text}"));
    }
}
