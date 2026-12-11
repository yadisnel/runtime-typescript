//! `-0` was read as the integer 0, so its sign was lost; it is the double minus zero, as `JSON.parse` reads it.

use rt_json_core::{Number, Value, parse, to_string};

#[test]
fn minus_zero_keeps_its_sign() {
    let value = parse(b"[-0,0,-0.0,-1]").expect("JSON");
    let Some(
        [Value::Number(Number::Float(minus)), zero, Value::Number(Number::Float(minus_point)), one],
    ) = value.as_array()
    else {
        panic!("{value:?}")
    };
    assert!(*minus == 0.0 && minus.is_sign_negative());
    assert!(*minus_point == 0.0 && minus_point.is_sign_negative());
    assert_eq!(zero, &Value::Number(Number::Int(0)));
    assert_eq!(one, &Value::Number(Number::Int(-1)));
    let again = parse(to_string(&value).expect("written").as_bytes()).expect("read back");
    assert_eq!(to_string(&again).expect("written"), to_string(&value).expect("written"));
}
