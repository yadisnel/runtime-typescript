//! A value of the server as the integers, the texts and the bytes of an answer.
//!
//! A value is its kind in the integers and then: nothing for null, 0 or 1 for a boolean, the integer, the length for
//! bytes, how many values follow for an array, and how many pairs for a map. A double, a text and an error have a text.

use rt_abi::calls::{Answer, Buffer};

use crate::resp3::Value;

const NULL: i64 = 0;
const BOOLEAN: i64 = 1;
const INTEGER: i64 = 2;
const DOUBLE: i64 = 3;
const TEXT: i64 = 4;
const BYTES: i64 = 5;
const ARRAY: i64 = 6;
const MAP: i64 = 7;
const ERROR: i64 = 8;

fn count(length: usize) -> i64 {
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// A number as JavaScript reads it.
fn double(value: f64) -> String {
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    value.to_string()
}

fn put_text(answer: &mut Answer, kind: i64, text: String) {
    answer.numbers.push(kind);
    answer.texts.push(text);
}

fn put_list(answer: &mut Answer, values: Vec<Value>, as_bytes: bool) {
    answer.numbers.extend([ARRAY, count(values.len())]);
    for value in values {
        put(answer, value, as_bytes);
    }
}

/// Adds a value. Its texts are bytes with `as_bytes`.
pub fn put(answer: &mut Answer, value: Value, as_bytes: bool) {
    match value {
        Value::Null => answer.numbers.push(NULL),
        Value::Boolean(value) => answer.numbers.extend([BOOLEAN, value.into()]),
        Value::Integer(value) => answer.numbers.extend([INTEGER, value]),
        Value::Double(value) => put_text(answer, DOUBLE, double(value)),
        Value::BigNumber(value) => put_text(answer, TEXT, value),
        Value::Text(bytes) | Value::Verbatim(_, bytes) if as_bytes => {
            answer.numbers.extend([BYTES, count(bytes.len())]);
            answer.bytes.push(Buffer::Outside(bytes));
        }
        Value::Text(bytes) | Value::Verbatim(_, bytes) => {
            let text = String::from_utf8(bytes);
            put_text(answer, TEXT, text.unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()));
        }
        Value::Error(error) => put_text(answer, ERROR, error.message),
        Value::Array(values) | Value::Set(values) | Value::Push(values) => put_list(answer, values, as_bytes),
        Value::Map(pairs) => {
            answer.numbers.extend([MAP, count(pairs.len())]);
            for (key, value) in pairs {
                put(answer, key, as_bytes);
                put(answer, value, as_bytes);
            }
        }
    }
}
