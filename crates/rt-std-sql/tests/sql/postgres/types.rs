//! Each type of the contract, in the bytes that `send` and `recv` of the server have.

use rt_std_sql::postgres::types::{Encoded, decode, encode, is_binary, kind};
use rt_std_sql::value::{Mismatch, Value};

fn unhex(text: &str) -> Vec<u8> {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(16)).collect();
    digits.chunks(2).map(|pair| u8::try_from(pair[0] * 16 + pair[1]).expect("a byte")).collect()
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(items)
}

#[test]
fn every_type_goes_and_comes_back() {
    for (kind, value, bytes) in [
        (kind::BOOL, Value::Bool(true), "01"),
        (kind::BOOL, Value::Bool(false), "00"),
        (kind::INT2, Value::Int(-2), "fffe"),
        (kind::INT4, Value::Int(i32::MIN.into()), "80000000"),
        (kind::INT8, Value::Int(i64::MAX), "7fffffffffffffff"),
        (kind::FLOAT4, Value::Float(1.5), "3fc00000"),
        (kind::FLOAT8, Value::Float(-0.1), "bfb999999999999a"),
        (kind::NUMERIC, Value::Decimal("-1234.50".into()), "0002 0000 4000 0002 04d2 1388"),
        (kind::NUMERIC, Value::Decimal("NaN".into()), "0000 0000 c000 0000"),
        (kind::NUMERIC, Value::Decimal("Infinity".into()), "0000 0000 d000 0000"),
        (kind::NUMERIC, Value::Decimal("-Infinity".into()), "0000 0000 f000 0000"),
        (kind::TEXT, text("ñ"), "c3b1"),
        (kind::VARCHAR, text(""), ""),
        (kind::BYTEA, Value::Bytes(vec![0, 255]), "00ff"),
        (kind::DATE, Value::Date(0), "ffffd533"),
        (kind::DATE, Value::Date(10_957), "00000000"),
        (kind::TIME, Value::Time(1), "0000000000000001"),
        (kind::TIMESTAMPTZ, Value::Timestamp(946_684_800_000_001), "0000000000000001"),
        (kind::TIMESTAMP, Value::DateTime(0), "fffca2fec4c82000"),
        (kind::JSON, Value::Json("{}".into()), "7b7d"),
        (kind::JSONB, Value::Json("{}".into()), "017b7d"),
        (
            1007,
            list(vec![Value::Int(1), Value::Null]),
            "00000001 00000001 00000017 00000002 00000001 00000004 00000001 ffffffff",
        ),
        (1009, list(vec![]), "00000000 00000000 00000019"),
        (
            1009,
            list(vec![list(vec![text("a")]), list(vec![text("b")])]),
            "00000002 00000000 00000019 00000002 00000001 00000001 00000001 00000001 61 00000001 62",
        ),
    ] {
        let bytes = unhex(bytes);
        assert_eq!(encode(&value, kind), Ok(Encoded { is_binary: true, bytes: Some(bytes.clone()) }), "{value:?}");
        assert!(is_binary(kind));
        assert_eq!(decode(Some(&bytes), kind), Ok(value));
    }
    assert_eq!(encode(&Value::Null, 9999), Ok(Encoded { is_binary: true, bytes: None }));
    assert_eq!(decode(None, kind::INT4), Ok(Value::Null));
}

#[test]
fn a_number_goes_into_another_type_when_it_is_the_same() {
    let bytes = |value: Value, kind: u32| encode(&value, kind).map(|encoded| encoded.bytes.expect("a value"));
    assert_eq!(bytes(Value::Int(-(1 << 53)), kind::FLOAT8), Ok((-9_007_199_254_740_992.0f64).to_be_bytes().to_vec()));
    assert_eq!(bytes(Value::Int(-1), kind::FLOAT8), Ok((-1.0f64).to_be_bytes().to_vec()));
    assert_eq!(bytes(Value::Int((1 << 53) + 1), kind::FLOAT8), Err(Mismatch));
    assert_eq!(bytes(Value::Float(0.1), kind::FLOAT4), Ok(0.1f32.to_be_bytes().to_vec()));
    assert_eq!(bytes(Value::Float(f64::INFINITY), kind::FLOAT4), Ok(f32::INFINITY.to_be_bytes().to_vec()));
    assert_eq!(bytes(Value::Float(1e300), kind::FLOAT4), Err(Mismatch));
    for (value, same) in [
        (Value::Int(70), "70"),
        (Value::Float(0.25), "0.25"),
        (Value::Float(f64::INFINITY), "Infinity"),
        (Value::Float(f64::NEG_INFINITY), "-Infinity"),
        (Value::Float(f64::NAN), "NaN"),
    ] {
        assert_eq!(bytes(value, kind::NUMERIC), bytes(Value::Decimal(same.into()), kind::NUMERIC), "{same}");
    }
    for (value, kind) in [
        (Value::Int(40_000), kind::INT2),
        (Value::Int(1 << 31), kind::INT4),
        (Value::Float(1.0), kind::INT4),
        (Value::Bool(true), kind::INT4),
        (Value::Int(1), kind::BOOL),
        (Value::Int(1), kind::TEXT),
        (text("a"), kind::BYTEA),
        (Value::Bytes(vec![]), kind::TEXT),
        (Value::Time(-1), kind::TIME),
        (Value::Time(86_400_000_001), kind::TIME),
        (Value::Date(i32::MIN), kind::DATE),
        (Value::Timestamp(i64::MIN), kind::TIMESTAMPTZ),
        (Value::DateTime(0), kind::TIMESTAMPTZ),
        (Value::Decimal("x".into()), kind::NUMERIC),
        (list(vec![]), kind::INT4),
        (list(vec![Value::Bool(true)]), 1007),
        (list(vec![list(vec![]), Value::Int(1)]), 1007),
        (list(vec![list(vec![])]), 1007),
        (list(vec![list(vec![Value::Int(1)]), list(vec![Value::Int(1), Value::Int(2)])]), 1007),
    ] {
        assert_eq!(encode(&value, kind), Err(Mismatch), "{value:?} {kind}");
    }
    let mut deep = Value::Int(1);
    for _ in 0..6 {
        deep = list(vec![deep]);
    }
    assert_eq!(decode(encode(&deep, 1007).expect("a list").bytes.as_deref(), 1007), Ok(deep.clone()));
    assert_eq!(encode(&list(vec![deep]), 1007), Err(Mismatch), "the server has six dimensions");
}

#[test]
fn a_type_of_no_name_goes_as_text() {
    for kind in [869, kind::TIMESTAMPTZ, kind::UUID, kind::INT4] {
        assert_eq!(encode(&text("x"), kind), Ok(Encoded { is_binary: false, bytes: Some(b"x".to_vec()) }));
    }
    assert!(!is_binary(869));
    assert_eq!(decode(Some(b"10.0.0.1"), 869), Ok(text("10.0.0.1")));
    let uuid = unhex("a0eebc999c0b4ef8bb6d6bb9bd380a11");
    assert_eq!(decode(Some(&uuid), kind::UUID), Ok(text("a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11")));
    for (kind, bytes, name) in [
        (kind::DATE, "7fffffff", "infinity"),
        (kind::DATE, "80000000", "-infinity"),
        (kind::TIMESTAMP, "7fffffffffffffff", "infinity"),
        (kind::TIMESTAMPTZ, "8000000000000000", "-infinity"),
    ] {
        assert_eq!(decode(Some(&unhex(bytes)), kind), Ok(text(name)));
    }
}

#[test]
fn damaged_bytes_are_of_no_type() {
    for (kind, bytes) in [
        (kind::BOOL, "02"),
        (kind::BOOL, ""),
        (kind::INT4, "0000"),
        (kind::INT8, "00000000000000000000"),
        (kind::TEXT, "ff"),
        (kind::JSONB, "027b7d"),
        (kind::JSONB, ""),
        (kind::UUID, "00"),
        (kind::DATE, "7ffffffe"),
        (kind::TIMESTAMP, "7ffffffffffffffe"),
        (869, "ff"),
        (kind::NUMERIC, ""),
        (kind::NUMERIC, "0001 0000 0000 0000"),
        (kind::NUMERIC, "0000 0000 1000 0000"),
        (kind::NUMERIC, "0001 0000 0000 0000 2710"),
        (kind::NUMERIC, "0000 0000 0000 4000"),
        (1007, ""),
        (1007, "00000001 00000000 00000014 00000001 00000001 00000004 00000001"),
        (
            1007,
            "00000007 00000000 00000017 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000001 00000004 00000001",
        ),
        (1007, "00000001 00000000 00000017 7fffffff 00000001 ffffffff"),
        (1007, "00000001 00000000 00000017 00000001 00000001 00000004 000001"),
        (1007, "00000001 00000000 00000017 00000001 00000001 ffffffff 00"),
        (1007, "00000001 00000000 00000017 00000000 00000001"),
        (1007, "00000000 00000000 00000017 00000004 00000001"),
    ] {
        assert_eq!(decode(Some(&unhex(bytes)), kind), Err(Mismatch), "{kind} {bytes}");
    }
    assert_eq!(Mismatch.to_string(), "the value is not of the type of the database");
}

#[test]
fn a_decimal_number_is_the_same_in_both_forms() {
    // The bytes are of another program, written in Python from the layout of `numeric_send`.
    for line in include_str!("../data/numeric.txt").lines() {
        let (number, bytes) = line.split_once(' ').expect("a number and its bytes");
        let bytes = unhex(bytes);
        assert_eq!(
            encode(&Value::Decimal(number.into()), kind::NUMERIC).expect("a number").bytes,
            Some(bytes.clone()),
            "{number}"
        );
        assert_eq!(decode(Some(&bytes), kind::NUMERIC), Ok(Value::Decimal(number.into())));
    }
    for (one, other) in [
        ("+1", "1"),
        ("1e3", "1000"),
        ("1.25E1", "12.5"),
        ("12e-3", "0.012"),
        (".5", "0.5"),
        ("5.", "5"),
        ("007", "7"),
        ("-0", "0"),
        ("1e-2", "0.01"),
    ] {
        let bytes = |number: &str| encode(&Value::Decimal(number.into()), kind::NUMERIC);
        assert!(bytes(one).is_ok() && bytes(one) == bytes(other), "{one}");
    }
    let long = "9".repeat(131_073);
    let small = format!("0.{}", "1".repeat(16_384));
    for wrong in [
        "",
        ".",
        "-",
        "1.2.3",
        "1e",
        "1e1x",
        "0x1",
        "--1",
        "1e131073",
        "0e131073",
        "1e-131073",
        "1e-16384",
        "ñ",
        &long,
        &small,
    ] {
        assert_eq!(encode(&Value::Decimal(wrong.into()), kind::NUMERIC), Err(Mismatch), "{wrong:.20}");
    }
    for right in [&long[1..], &small[..small.len() - 1]] {
        let bytes = encode(&Value::Decimal(right.into()), kind::NUMERIC).expect("a number").bytes;
        assert_eq!(decode(bytes.as_deref(), kind::NUMERIC), Ok(Value::Decimal(right.into())));
    }
}
