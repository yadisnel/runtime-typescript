//! Each type in the binary format, with the examples of the documentation.

use rt_std_sql::mysql::types::{decode, encode, kind, name_of};
use rt_std_sql::mysql::wire::{Column, Values};
use rt_std_sql::value::{Mismatch, Value};

const DAY: i64 = 86_400_000_000;

fn column(kind: u8) -> Column {
    Column {
        name: "a".into(),
        table: String::new(),
        kind,
        length: 0,
        is_nullable: true,
        values: Values::Any,
        is_unsigned: false,
        is_binary: false,
    }
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

#[test]
fn a_parameter_goes_with_its_type() {
    let long = |length: usize| Value::Bytes(vec![1; length]);
    let with = |head: &[u8], length: usize| [head, &vec![1; length]].concat();
    for (value, kind, bytes) in [
        (Value::Null, kind::NULL, vec![]),
        (Value::Bool(true), kind::TINY, vec![1]),
        (Value::Int(-2), kind::LONGLONG, vec![254, 255, 255, 255, 255, 255, 255, 255]),
        (Value::Float(10.2), kind::DOUBLE, vec![0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x24, 0x40]),
        (Value::Decimal("1.50".into()), kind::NEWDECIMAL, b"\x041.50".to_vec()),
        (text("foo"), kind::VAR_STRING, b"\x03foo".to_vec()),
        (Value::Json("{}".into()), kind::VAR_STRING, b"\x02{}".to_vec()),
        (long(250), kind::BLOB, with(&[250], 250)),
        (long(251), kind::BLOB, with(&[0xFC, 251, 0], 251)),
        (long(65_535), kind::BLOB, with(&[0xFC, 255, 255], 65_535)),
        (long(65_536), kind::BLOB, with(&[0xFD, 0, 0, 1], 65_536)),
        (long(1 << 24), kind::BLOB, with(&[0xFE, 0, 0, 0, 1, 0, 0, 0, 0], 1 << 24)),
        (
            Value::DateTime(14_899 * DAY + 70_050_000_001),
            kind::DATETIME,
            vec![11, 0xDA, 7, 10, 17, 19, 27, 30, 1, 0, 0, 0],
        ),
        (Value::Timestamp(-1), kind::DATETIME, vec![11, 0xB1, 7, 12, 31, 23, 59, 59, 0x3F, 0x42, 0x0F, 0]),
        (Value::Array(vec![Value::Int(7)]), kind::VAR_STRING, b"\x03[7]".to_vec()),
        (Value::Date(14_899), kind::DATE, vec![4, 0xDA, 7, 10, 17]),
        (Value::Time(70_050_000_001), kind::TIME, vec![12, 0, 0, 0, 0, 0, 19, 27, 30, 1, 0, 0, 0]),
    ] {
        let mut out = Vec::new();
        assert_eq!(encode(&value, &mut out), Ok(kind));
        assert!(out == bytes, "{kind}");
    }
    for value in [
        Value::Float(f64::NAN),
        Value::Float(f64::INFINITY),
        Value::Time(-1),
        Value::Time(DAY),
        Value::Array(vec![Value::Time(-1)]),
        Value::Date(i32::MAX),
        Value::Date(2_932_897),
        Value::Date(-719_529),
    ] {
        assert_eq!(encode(&value, &mut Vec::new()), Err(Mismatch), "{value:?}");
    }
}

#[test]
fn a_value_comes_from_its_column() {
    for (kind, bytes, value) in [
        (kind::TINY, &[0xFF][..], Value::Int(-1)),
        (kind::SHORT, &[1, 0x80], Value::Int(-32_767)),
        (kind::YEAR, &[0xDA, 7], Value::Int(2010)),
        (kind::LONG, &[1, 0, 0, 0], Value::Int(1)),
        (kind::INT24, &[255, 255, 255, 255], Value::Int(-1)),
        (kind::LONGLONG, &[0, 0, 0, 0, 0, 0, 0, 0x80], Value::Int(i64::MIN)),
        (kind::FLOAT, &[0, 0, 0xC0, 0x3F], Value::Float(1.5)),
        (kind::DOUBLE, &[0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x24, 0x40], Value::Float(10.2)),
        (kind::NEWDECIMAL, b"-1.50", Value::Decimal("-1.50".into())),
        (kind::JSON, b"{}", Value::Json("{}".into())),
        (kind::VAR_STRING, "ñ".as_bytes(), text("ñ")),
        (kind::BIT, &[1], Value::Bytes(vec![1])),
        (kind::GEOMETRY, &[1], Value::Bytes(vec![1])),
        (kind::DATETIME, &[0xDA, 7, 10, 17, 19, 27, 30, 1, 0, 0, 0], Value::DateTime(14_899 * DAY + 70_050_000_001)),
        (kind::TIMESTAMP, &[0xDA, 7, 10, 17, 19, 27, 30], Value::Timestamp(14_899 * DAY + 70_050_000_000)),
        (kind::DATETIME, &[0xDA, 7, 10, 17], Value::DateTime(14_899 * DAY)),
        (kind::DATE, &[0xDA, 7, 10, 17], Value::Date(14_899)),
        (kind::DATE, &[], text("0000-00-00")),
        (kind::DATETIME, &[], text("0000-00-00 00:00:00")),
        (kind::TIMESTAMP, &[0xEA, 7, 2, 0, 1, 2, 3, 4, 0, 0, 0], text("2026-02-00 01:02:03.000004")),
        (kind::TIME, &[], Value::Time(0)),
        (kind::TIME, &[0, 0, 0, 0, 0, 19, 27, 30], Value::Time(70_050_000_000)),
        (kind::TIME, &[1, 120, 0, 0, 0, 19, 27, 30, 1, 0, 0, 0], text("-2899:27:30.000001")),
        (kind::TIME, &[0, 1, 0, 0, 0, 1, 0, 0], text("25:00:00")),
        (kind::TIME, &[1, 0, 0, 0, 0, 1, 0, 0], text("-01:00:00")),
    ] {
        assert_eq!(decode(Some(bytes), &column(kind)), Ok(value), "{kind}");
    }
    assert_eq!(decode(None, &column(kind::LONG)), Ok(Value::Null));
    let unsigned = |kind| Column { is_unsigned: true, ..column(kind) };
    assert_eq!(decode(Some(&[0xFF]), &unsigned(kind::TINY)), Ok(Value::Int(255)));
    assert_eq!(decode(Some(&[0xFF; 8]), &unsigned(kind::LONGLONG)), Ok(Value::Decimal("18446744073709551615".into())));
    let binary = Column { is_binary: true, ..column(kind::STRING) };
    assert_eq!(decode(Some(&[0xFF]), &binary), Ok(Value::Bytes(vec![0xFF])));
}

#[test]
fn damaged_bytes_are_of_no_type() {
    for (kind, bytes) in [
        (kind::LONG, &[][..]),
        (kind::LONGLONG, &[0; 9]),
        (kind::FLOAT, &[0; 3]),
        (kind::DOUBLE, &[0; 9]),
        (kind::STRING, &[0xFF]),
        (kind::NEWDECIMAL, &[0xFF]),
        (kind::JSON, &[0xFF]),
        (kind::DATE, &[0xDA]),
        (kind::DATE, &[0xDA, 7, 1]),
        (kind::DATE, &[0xDA, 7, 13, 1]),
        (kind::DATE, &[0xDA, 7, 1, 32]),
        (kind::DATE, &[0x10, 0x27, 2, 0]),
        (kind::DATE, &[0xDA, 7, 1, 1, 1, 0, 0]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 24, 0, 0]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 60, 0]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 0, 60]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 0]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 0, 0, 0x40, 0x42, 0x0F, 0]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 0, 0, 1]),
        (kind::DATETIME, &[0xDA, 7, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0]),
        (kind::TIME, &[0]),
        (kind::TIME, &[0, 0, 0, 0]),
        (kind::TIME, &[0, 0, 0, 0, 0]),
    ] {
        assert_eq!(decode(Some(bytes), &column(kind)), Err(Mismatch), "{kind} {bytes:?}");
    }
}

#[test]
fn a_column_has_the_name_of_its_type() {
    let named = |kind, change: fn(Column) -> Column| name_of(&change(column(kind)));
    assert_eq!(named(kind::TINY, |one| Column { length: 1, ..one }), "tinyint(1)");
    assert_eq!(named(kind::TINY, |one| Column { length: 4, ..one }), "tinyint");
    assert_eq!(named(kind::LONGLONG, |one| Column { is_unsigned: true, ..one }), "bigint unsigned");
    assert_eq!(named(kind::YEAR, |one| Column { is_unsigned: true, ..one }), "year");
    assert_eq!(named(kind::VAR_STRING, |one| one), "varchar");
    assert_eq!(named(kind::BLOB, |one| Column { is_binary: true, ..one }), "blob");
    assert_eq!(named(kind::BLOB, |one| one), "text");
    assert_eq!(named(kind::STRING, |one| Column { values: Values::Enum, ..one }), "enum");
    assert_eq!(named(kind::STRING, |one| Column { values: Values::Set, ..one }), "set");
    assert_eq!(named(kind::GEOMETRY, |one| Column { is_unsigned: true, ..one }), "");
}
