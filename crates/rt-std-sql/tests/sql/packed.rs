//! The values between the program and the drivers.

use rt_std_sql::decode::{Field, Kind};
use rt_std_sql::packed::{Malformed, fields, put, values};
use rt_std_sql::value::Value;

fn packed(items: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for item in items {
        put(item, &mut out);
    }
    out
}

#[test]
fn each_value_comes_back() {
    let all = [
        Value::Null,
        Value::Bool(true),
        Value::Bool(false),
        Value::Int(i64::MIN),
        Value::Float(-0.5),
        Value::Decimal("1.50".into()),
        Value::Text("ñ".into()),
        Value::Bytes(vec![0, 255]),
        Value::Timestamp(-1),
        Value::DateTime(i64::MAX),
        Value::Date(i32::MIN),
        Value::Time(1),
        Value::Json("[1]".into()),
        Value::Array(vec![Value::Array(vec![]), Value::Null, Value::Text(String::new())]),
    ];
    assert_eq!(values(&packed(&all)), Ok(all.to_vec()));
    assert_eq!(values(&[]), Ok(vec![]));
}

#[test]
fn bytes_that_are_cut_are_an_error() {
    let list = Value::Array(vec![Value::Int(1), Value::Text("ab".into()), Value::Bool(true)]);
    let whole = packed(&[list]);
    for length in 1..whole.len() {
        assert_eq!(values(&whole[..length]), Err(Malformed), "{length}");
    }
    for wrong in [&[13, 0, 0, 0, 0, 0, 0, 0, 0][..], &[5, 1, 0, 0, 0, 0xFF], &[9, 0, 0, 0, 0, 1, 0, 0, 0]] {
        assert_eq!(values(wrong), Err(Malformed));
    }
    let deep = [12, 1, 0, 0, 0].repeat(40);
    assert_eq!(values(&deep), Err(Malformed));
}

#[test]
fn a_line_says_the_type_and_the_name_of_a_field() {
    let names = "boolean i32 i64 f64 decimal bigint string bytes timestamp plainDate plainTime plainDateTime object";
    let kinds = [
        Kind::Boolean,
        Kind::I32,
        Kind::I64,
        Kind::F64,
        Kind::Decimal,
        Kind::BigInt,
        Kind::String,
        Kind::Bytes,
        Kind::Timestamp,
        Kind::PlainDate,
        Kind::PlainTime,
        Kind::PlainDateTime,
        Kind::Json,
    ];
    for (name, kind) in names.split(' ').zip(kinds) {
        let field = Field { name: "a b".into(), kind: kind.clone() };
        assert_eq!(fields(&format!("{name} a b")).as_deref(), Ok(&[field][..]));
        let list = Kind::Nullable(Box::new(Kind::Array(Box::new(Kind::Nullable(Box::new(kind))))));
        let field = Field { name: String::new(), kind: list };
        assert_eq!(fields(&format!("?[]?{name} ")).as_deref(), Ok(&[field][..]));
    }
    assert_eq!(fields("").as_deref(), Ok(&[][..]));
    assert_eq!(fields("i32 a\ni64 b").map(|fields| fields.len()), Ok(2));
    for wrong in ["i32", "text a", "?", "[] a"] {
        assert_eq!(fields(wrong), Err(Malformed), "{wrong}");
    }
}
