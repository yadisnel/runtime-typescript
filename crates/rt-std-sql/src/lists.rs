//! Lists in a database that has none: MySQL and SQLite keep them as JSON (`contracts/type-mapping.md`). A value that
//! JSON has no type for is the text that SQLite keeps, a `decimal` is a text with all its digits, and bytes are in
//! base64.

use rt_sqlite::Value as Stored;
use rt_std_encoding::{Base64, base64};
use rt_std_json::{Index, Kind as Token, Reader, SyntaxError, write_f64, write_string};

use crate::decode::{Kind, convert};
use crate::sqlite;
use crate::value::{Mismatch, Value};

impl From<SyntaxError> for Mismatch {
    fn from(_: SyntaxError) -> Self {
        Self
    }
}

/// The text of a list.
///
/// # Errors
///
/// [`Mismatch`] for a number that is not one and for a date that SQLite does not keep.
pub(crate) fn text_of(items: &[Value]) -> Result<String, Mismatch> {
    let items = items.iter().map(item).collect::<Result<Vec<String>, Mismatch>>()?;
    Ok(format!("[{}]", items.join(",")))
}

fn item(value: &Value) -> Result<String, Mismatch> {
    let written = |write: &dyn Fn(&mut Vec<u8>)| {
        let mut out = Vec::new();
        write(&mut out);
        String::from_utf8(out).map_err(|_| Mismatch)
    };
    Ok(match value {
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) if value.is_finite() => written(&|out| write_f64(out, *value))?,
        Value::Float(_) => return Err(Mismatch),
        Value::Bytes(bytes) => written(&|out| write_string(out, &base64::encode(bytes, false, true)))?,
        Value::Array(items) => text_of(items)?,
        Value::Json(text) => text.clone(),
        other => match sqlite::encode(other)? {
            Stored::Text(text) => written(&|out| write_string(out, text.as_bytes()))?,
            _ => return Err(Mismatch),
        },
    })
}

/// The list of `text`, with elements of the type `kind`.
///
/// # Errors
///
/// [`Mismatch`] for a text that is no list of them.
pub(crate) fn read(text: &str, kind: &Kind) -> Result<Value, Mismatch> {
    let index = Index::new(text.as_bytes())?;
    let mut reader = Reader::new(text.as_bytes(), &index);
    let list = read_list(text, &mut reader, kind)?;
    reader.finish()?;
    Ok(list)
}

fn read_list(text: &str, from: &mut Reader<'_>, kind: &Kind) -> Result<Value, Mismatch> {
    from.array()?;
    let mut items = Vec::new();
    while from.element()? {
        items.push(read_item(text, from, kind)?);
    }
    Ok(Value::Array(items))
}

fn read_item(text: &str, from: &mut Reader<'_>, kind: &Kind) -> Result<Value, Mismatch> {
    let token = from.kind()?;
    let kind = match kind {
        Kind::Nullable(_) if token == Token::Null => return Ok(from.null().map(|()| Value::Null)?),
        Kind::Nullable(kind) => kind,
        kind => kind,
    };
    let value = match (kind, token) {
        (Kind::Array(kind), _) => return read_list(text, from, kind),
        (Kind::Json, _) => {
            let start = from.position();
            from.skip()?;
            Value::Json(text.get(start..from.position()).ok_or(Mismatch)?.trim_end().to_owned())
        }
        (_, Token::Boolean) => Value::Bool(from.boolean()?),
        (_, Token::Number) => {
            let number = from.number()?;
            match (kind, number.text().parse()) {
                (Kind::Decimal | Kind::BigInt, _) => sqlite::read(&Stored::Text(number.text().to_owned()), kind)?,
                (_, Ok(whole)) => Value::Int(whole),
                _ => Value::Float(number.as_f64().map_err(|_| Mismatch)?),
            }
        }
        (Kind::Bytes, Token::String) => {
            Value::Bytes(base64::decode(&from.string()?, Base64::default()).map_err(|_| Mismatch)?)
        }
        (_, Token::String) => {
            let held = String::from_utf8(from.string()?.into_owned()).map_err(|_| Mismatch)?;
            sqlite::read(&Stored::Text(held), kind)?
        }
        _ => return Err(Mismatch),
    };
    convert(value, kind)
}
