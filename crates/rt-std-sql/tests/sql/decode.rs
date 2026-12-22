//! Rows in their row type (FR-003).

use std::rc::Rc;

use rt_std_sql::decode::{DecodeError, Field, Kind, Plan, Reason};
use rt_std_sql::value::{Mismatch, Value};

fn plan(fields: &[(&str, Kind)], columns: &[&str]) -> Result<Plan, DecodeError> {
    let fields: Rc<[Field]> =
        fields.iter().map(|(name, kind)| Field { name: (*name).into(), kind: kind.clone() }).collect();
    Plan::new(fields, columns)
}

fn one(value: &Value, kind: Kind) -> Result<Value, Reason> {
    let plan = plan(&[("a", kind)], &["a"]).expect("a plan");
    plan.decode(|_| Ok(value.clone())).map(|mut values| values.remove(0)).map_err(|error| error.reason)
}

fn decimal(text: &str) -> Value {
    Value::Decimal(text.into())
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

#[test]
fn each_field_takes_the_column_of_its_name() {
    let plan = plan(&[("name", Kind::String), ("id", Kind::I64)], &["id", "other", "name", "other"]).expect("a plan");
    let row = [Value::Int(1), Value::Null, text("ana"), Value::Null];
    assert_eq!(plan.decode(|at| Ok(row[at].clone())), Ok(vec![text("ana"), Value::Int(1)]));
}

#[test]
fn an_error_names_the_column() {
    let fields = [("id", Kind::I64), ("name", Kind::String)];
    for (columns, reason, message) in [
        (&["id"][..], Reason::Missing, "the result has no column \"name\""),
        (&["name", "id", "name"], Reason::Repeated, "the result has several columns \"name\""),
    ] {
        let error = plan(&fields, columns).expect_err("no plan");
        assert_eq!((error.column.as_str(), error.reason, error.to_string().as_str()), ("name", reason, message));
    }
    let plan = plan(&fields, &["id", "name"]).expect("a plan");
    let read = |second: Result<Value, Mismatch>| {
        plan.decode(|at| if at == 0 { Ok(Value::Int(1)) } else { second.clone() }).expect_err("no row").to_string()
    };
    assert_eq!(read(Ok(Value::Null)), "the column \"name\" is null, and its field is not");
    assert_eq!(read(Ok(Value::Int(1))), "the value of the column \"name\" is not of the type of its field");
    assert_eq!(read(Err(Mismatch)), "the value of the column \"name\" is not of the type of its field");
    assert_eq!(DecodeError::CODE, "ERR_SQL_DECODE");
}

#[test]
fn a_value_goes_into_a_field_when_it_is_the_same() {
    let json = || Value::Json("[1]".into());
    for (value, kind) in [
        (Value::Bool(true), Kind::Boolean),
        (Value::Int(i32::MAX.into()), Kind::I32),
        (Value::Int(i64::MIN), Kind::I64),
        (Value::Float(0.5), Kind::F64),
        (decimal("-1.50"), Kind::Decimal),
        (decimal("-123456789012345678901234567890"), Kind::BigInt),
        (text("ñ"), Kind::String),
        (Value::Bytes(vec![0]), Kind::Bytes),
        (Value::Timestamp(1), Kind::Timestamp),
        (Value::Date(1), Kind::PlainDate),
        (Value::Time(1), Kind::PlainTime),
        (Value::DateTime(1), Kind::PlainDateTime),
        (json(), Kind::Json),
        (json(), Kind::Array(Box::new(Kind::I32))),
        (Value::Array(vec![Value::Int(1)]), Kind::Array(Box::new(Kind::I32))),
        (Value::Array(vec![Value::Null]), Kind::Array(Box::new(Kind::Nullable(Box::new(Kind::I32))))),
        (Value::Null, Kind::Nullable(Box::new(Kind::I32))),
        (Value::Int(1), Kind::Nullable(Box::new(Kind::I32))),
    ] {
        assert_eq!(one(&value, kind), Ok(value));
    }
    for (value, kind, expected) in [
        (Value::Int(1), Kind::Boolean, Value::Bool(true)),
        (Value::Int(0), Kind::Boolean, Value::Bool(false)),
        (Value::Int(-(1 << 53)), Kind::F64, Value::Float(-9_007_199_254_740_992.0)),
        (Value::Int(-7), Kind::Decimal, decimal("-7")),
        (Value::Int(7), Kind::BigInt, decimal("7")),
        (text("[1]"), Kind::Json, json()),
        (text("[1]"), Kind::Array(Box::new(Kind::I32)), json()),
    ] {
        assert_eq!(one(&value, kind), Ok(expected));
    }
}

#[test]
fn a_value_that_would_change_is_an_error() {
    for (value, kind) in [
        (Value::Int(2), Kind::Boolean),
        (Value::Int(1 << 31), Kind::I32),
        (Value::Int((1 << 53) + 1), Kind::F64),
        (Value::Float(1.0), Kind::I64),
        (decimal("1"), Kind::I64),
        (decimal("NaN"), Kind::Decimal),
        (decimal("-Infinity"), Kind::Decimal),
        (decimal("NaN"), Kind::BigInt),
        (decimal("1.0"), Kind::BigInt),
        (text("infinity"), Kind::Timestamp),
        (Value::Timestamp(0), Kind::PlainDateTime),
        (Value::Bytes(vec![]), Kind::String),
        (Value::Int(1), Kind::Nullable(Box::new(Kind::String))),
        (Value::Array(vec![Value::Null]), Kind::Array(Box::new(Kind::I32))),
        (Value::Int(1), Kind::Array(Box::new(Kind::I32))),
    ] {
        assert_eq!(one(&value, kind), Err(Reason::Mismatch), "{value:?}");
    }
}
