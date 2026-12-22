//! The values in the formats of the server: the binary one of the types of the contract, and the text of the others.

use crate::postgres::numeric;
use crate::value::{Mismatch, Value, exact};

/// The numbers of the types, from `pg_type.dat`.
pub mod kind {
    /// `boolean`
    pub const BOOL: u32 = 16;
    /// `bytea`
    pub const BYTEA: u32 = 17;
    /// `bigint`
    pub const INT8: u32 = 20;
    /// `smallint`
    pub const INT2: u32 = 21;
    /// `integer`
    pub const INT4: u32 = 23;
    /// `text`
    pub const TEXT: u32 = 25;
    /// `json`
    pub const JSON: u32 = 114;
    /// `real`
    pub const FLOAT4: u32 = 700;
    /// `double precision`
    pub const FLOAT8: u32 = 701;
    /// `char(n)`
    pub const BPCHAR: u32 = 1042;
    /// `varchar`
    pub const VARCHAR: u32 = 1043;
    /// `date`
    pub const DATE: u32 = 1082;
    /// `time`
    pub const TIME: u32 = 1083;
    /// `timestamp`
    pub const TIMESTAMP: u32 = 1114;
    /// `timestamptz`
    pub const TIMESTAMPTZ: u32 = 1184;
    /// `numeric`
    pub const NUMERIC: u32 = 1700;
    /// `uuid`
    pub const UUID: u32 = 2950;
    /// `jsonb`
    pub const JSONB: u32 = 3802;
}

/// The type of a list and that of its elements.
const LISTS: [(u32, u32); 18] = [
    (1000, kind::BOOL),
    (1001, kind::BYTEA),
    (1005, kind::INT2),
    (1007, kind::INT4),
    (1009, kind::TEXT),
    (1014, kind::BPCHAR),
    (1015, kind::VARCHAR),
    (1016, kind::INT8),
    (1021, kind::FLOAT4),
    (1022, kind::FLOAT8),
    (1115, kind::TIMESTAMP),
    (1182, kind::DATE),
    (1183, kind::TIME),
    (1185, kind::TIMESTAMPTZ),
    (1231, kind::NUMERIC),
    (2951, kind::UUID),
    (199, kind::JSON),
    (3807, kind::JSONB),
];
/// PostgreSQL counts from 2000-01-01.
const EPOCH_DAYS: i32 = 10_957;
const EPOCH_MICROS: i64 = 10_957 * 86_400_000_000;
const DAY_MICROS: i64 = 86_400_000_000;
/// The most dimensions of a list.
const MOST_DIMENSIONS: u32 = 6;

/// The bytes of a parameter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    /// Whether they are in the binary format.
    pub is_binary: bool,
    /// The bytes, or `None` for `NULL`.
    pub bytes: Option<Vec<u8>>,
}

fn element_of(list: u32) -> Option<u32> {
    LISTS.iter().find(|(known, _)| *known == list).map(|(_, element)| *element)
}

/// Whether the values of a type come in the binary format. The others come as text.
#[must_use]
pub fn is_binary(kind: u32) -> bool {
    LISTS.iter().any(|(list, element)| kind == *list || kind == *element)
}

/// Writes a value for a parameter of a type.
///
/// # Errors
///
/// [`Mismatch`], also for a number that does not fit.
pub fn encode(value: &Value, kind: u32) -> Result<Encoded, Mismatch> {
    if *value == Value::Null {
        return Ok(Encoded { is_binary: true, bytes: None });
    }
    if let (Value::Array(items), Some(element)) = (value, element_of(kind)) {
        return Ok(Encoded { is_binary: true, bytes: Some(encode_list(items, element)?) });
    }
    if let Some(bytes) = binary(value, kind) {
        return Ok(Encoded { is_binary: true, bytes: Some(bytes) });
    }
    // The server reads a text as any type: `inet`, an enumeration, or a date that a person wrote.
    match value {
        Value::Text(text) | Value::Json(text) if kind != kind::BYTEA => {
            Ok(Encoded { is_binary: false, bytes: Some(text.clone().into_bytes()) })
        }
        _ => Err(Mismatch),
    }
}

/// The bytes of a value that goes into its type without a text.
pub(crate) fn binary(value: &Value, kind: u32) -> Option<Vec<u8>> {
    Some(match (kind, value) {
        (kind::BOOL, Value::Bool(value)) => vec![u8::from(*value)],
        (kind::INT2, Value::Int(value)) => i16::try_from(*value).ok()?.to_be_bytes().to_vec(),
        (kind::INT4, Value::Int(value)) => i32::try_from(*value).ok()?.to_be_bytes().to_vec(),
        (kind::INT8, Value::Int(value)) => value.to_be_bytes().to_vec(),
        (kind::FLOAT4, Value::Float(value)) => narrow(*value)?.to_be_bytes().to_vec(),
        (kind::FLOAT8, Value::Float(value)) => value.to_be_bytes().to_vec(),
        (kind::FLOAT4 | kind::FLOAT8, Value::Int(value)) => return binary(&Value::Float(exact(*value)?), kind),
        (kind::NUMERIC, Value::Int(value)) => numeric::encode(&value.to_string())?,
        (kind::NUMERIC, Value::Decimal(value)) => numeric::encode(value)?,
        (kind::NUMERIC, Value::Float(value)) => numeric::encode(&decimal(*value))?,
        (kind::TEXT | kind::VARCHAR | kind::BPCHAR, Value::Text(text))
        | (kind::TEXT | kind::VARCHAR | kind::BPCHAR | kind::JSON, Value::Json(text)) => text.clone().into_bytes(),
        (kind::BYTEA, Value::Bytes(bytes)) => bytes.clone(),
        (kind::TIMESTAMPTZ, Value::Timestamp(micros)) | (kind::TIMESTAMP, Value::DateTime(micros)) => {
            micros.checked_sub(EPOCH_MICROS)?.to_be_bytes().to_vec()
        }
        (kind::DATE, Value::Date(days)) => days.checked_sub(EPOCH_DAYS)?.to_be_bytes().to_vec(),
        (kind::TIME, Value::Time(micros)) if (0..=DAY_MICROS).contains(micros) => micros.to_be_bytes().to_vec(),
        // The first byte is the version of the format.
        (kind::JSONB, Value::Json(text)) => [&[1], text.as_bytes()].concat(),
        _ => return None,
    })
}

/// A `real` that is the same number, or the nearest one. The text of a number reads as the nearest one.
fn narrow(value: f64) -> Option<f32> {
    let short: f32 = value.to_string().parse().ok()?;
    (short.is_finite() || !value.is_finite()).then_some(short)
}

fn decimal(value: f64) -> String {
    match value {
        f64::INFINITY => "Infinity".to_owned(),
        f64::NEG_INFINITY => "-Infinity".to_owned(),
        value => value.to_string(),
    }
}

/// A list: its dimensions, whether it has a `NULL`, the type of its elements, and each one with its length.
fn encode_list(items: &[Value], element: u32) -> Result<Vec<u8>, Mismatch> {
    let mut lengths = Vec::new();
    let mut level: Vec<&Value> = Vec::new();
    let mut next: Vec<&Value> = items.iter().collect();
    // Each level of a list has lists of the same length.
    while !next.is_empty() {
        lengths.push(next.len());
        level = next;
        next = Vec::new();
        if level.iter().any(|item| matches!(item, Value::Array(_))) {
            let mut inside = None;
            for item in &level {
                let Value::Array(items) = item else { return Err(Mismatch) };
                if *inside.get_or_insert(items.len()) != items.len() {
                    return Err(Mismatch);
                }
                next.extend(items);
            }
        }
    }
    let mut out = Vec::new();
    let mut number = |value: usize| -> Result<(), Mismatch> {
        out.extend_from_slice(&i32::try_from(value).map_err(|_| Mismatch)?.to_be_bytes());
        Ok(())
    };
    let count = u32::try_from(lengths.len()).ok().filter(|count| *count <= MOST_DIMENSIONS).ok_or(Mismatch)?;
    number(count as usize)?;
    number(usize::from(level.contains(&&Value::Null)))?;
    number(element as usize)?;
    let mut before = 1;
    for length in lengths {
        number(length / before)?;
        // The first place is the 1.
        number(1)?;
        before = length;
    }
    for item in level {
        let bytes = match item {
            Value::Null => None,
            item => Some(binary(item, element).ok_or(Mismatch)?),
        };
        crate::postgres::wire::value(&mut out, bytes.as_deref());
    }
    Ok(out)
}

/// Reads a value of a type, in the format that [`is_binary`] says.
///
/// # Errors
///
/// [`Mismatch`].
pub fn decode(bytes: Option<&[u8]>, kind: u32) -> Result<Value, Mismatch> {
    let Some(bytes) = bytes else { return Ok(Value::Null) };
    if let Some(element) = element_of(kind) {
        return decode_list(bytes, element);
    }
    Ok(match kind {
        kind::BOOL => match bytes {
            [0] => Value::Bool(false),
            [1] => Value::Bool(true),
            _ => return Err(Mismatch),
        },
        kind::BYTEA => Value::Bytes(bytes.to_vec()),
        kind::INT2 => Value::Int(i16::from_be_bytes(fixed(bytes)?).into()),
        kind::INT4 => Value::Int(i32::from_be_bytes(fixed(bytes)?).into()),
        kind::INT8 => Value::Int(i64::from_be_bytes(fixed(bytes)?)),
        kind::FLOAT4 => Value::Float(f32::from_be_bytes(fixed(bytes)?).into()),
        kind::FLOAT8 => Value::Float(f64::from_be_bytes(fixed(bytes)?)),
        kind::NUMERIC => Value::Decimal(numeric::decode(bytes).ok_or(Mismatch)?),
        kind::DATE => {
            let days = i32::from_be_bytes(fixed(bytes)?);
            endless(i64::from(days), i32::MIN.into(), i32::MAX.into())
                .map_or_else(|| days.checked_add(EPOCH_DAYS).map(Value::Date), Some)
                .ok_or(Mismatch)?
        }
        kind::TIME => Value::Time(i64::from_be_bytes(fixed(bytes)?)),
        kind::TIMESTAMP | kind::TIMESTAMPTZ => {
            let micros = i64::from_be_bytes(fixed(bytes)?);
            let make = if kind == kind::TIMESTAMP { Value::DateTime } else { Value::Timestamp };
            endless(micros, i64::MIN, i64::MAX)
                .map_or_else(|| micros.checked_add(EPOCH_MICROS).map(make), Some)
                .ok_or(Mismatch)?
        }
        kind::UUID => Value::Text(uuid(fixed(bytes)?)),
        kind::JSON => Value::Json(text(bytes)?),
        kind::JSONB => Value::Json(text(bytes.strip_prefix(&[1]).ok_or(Mismatch)?)?),
        _ => Value::Text(text(bytes)?),
    })
}

fn fixed<const N: usize>(bytes: &[u8]) -> Result<[u8; N], Mismatch> {
    bytes.try_into().map_err(|_| Mismatch)
}

fn text(bytes: &[u8]) -> Result<String, Mismatch> {
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_| Mismatch)
}

/// The dates before and after all the others. No type of `rt` has them, so they are a text.
fn endless(value: i64, first: i64, last: i64) -> Option<Value> {
    if value == first {
        Some(Value::Text("-infinity".to_owned()))
    } else {
        (value == last).then(|| Value::Text("infinity".to_owned()))
    }
}

fn uuid(bytes: [u8; 16]) -> String {
    let number = format!("{:032x}", u128::from_be_bytes(bytes));
    let parts = [&number[..8], &number[8..12], &number[12..16], &number[16..20], &number[20..]];
    parts.join("-")
}

fn decode_list(bytes: &[u8], element: u32) -> Result<Value, Mismatch> {
    let mut rest = bytes;
    let count = number(&mut rest)?;
    let (_, kind) = (number(&mut rest)?, number(&mut rest)?);
    if count > MOST_DIMENSIONS || kind != element {
        return Err(Mismatch);
    }
    let mut lengths = Vec::new();
    for _ in 0..count {
        lengths.push(number(&mut rest)?);
        // The first place, which a list of `rt` always has in 0.
        number(&mut rest)?;
    }
    if lengths.is_empty() {
        return if rest.is_empty() { Ok(Value::Array(Vec::new())) } else { Err(Mismatch) };
    }
    let list = decode_level(&mut rest, &lengths, element)?;
    if rest.is_empty() { Ok(list) } else { Err(Mismatch) }
}

fn number(rest: &mut &[u8]) -> Result<u32, Mismatch> {
    let (bytes, after) = rest.split_first_chunk().ok_or(Mismatch)?;
    *rest = after;
    Ok(u32::from_be_bytes(*bytes))
}

fn decode_level(rest: &mut &[u8], lengths: &[u32], element: u32) -> Result<Value, Mismatch> {
    let Some((length, inside)) = lengths.split_first() else {
        let length = number(rest)?;
        if length == u32::MAX {
            return Ok(Value::Null);
        }
        let (bytes, after) = rest.split_at_checked(length as usize).ok_or(Mismatch)?;
        *rest = after;
        return decode(Some(bytes), element);
    };
    if *length == 0 {
        return Err(Mismatch);
    }
    // Each element has four bytes at least, so a false length ends with the bytes.
    (0..*length).map(|_| decode_level(rest, inside, element)).collect::<Result<_, _>>().map(Value::Array)
}
