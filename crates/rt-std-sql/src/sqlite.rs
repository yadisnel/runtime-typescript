//! SQLite: how a database opens, and the values that it has no type for, which go as texts.

use std::path::Path;
use std::time::{Duration, Instant};

use rt_sqlite::{Connection, Error, Options, Value as Stored};

use crate::decode::{DecodeError, Kind, Plan};
use crate::lists;
use crate::value::{Mismatch, Value, civil_from_days, days_from_civil};

const DAY_MICROS: i64 = 86_400_000_000;
const SECOND: i64 = 1_000_000;
/// `SQLITE_ERROR`, `SQLITE_BUSY` and `SQLITE_MISUSE`.
const ERROR: i32 = 1;
const BUSY: i32 = 5;
const MISUSE: i32 = 21;
/// The time between two attempts to change the mode of a file.
const PAUSE: Duration = Duration::from_millis(1);

/// How a database opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Whether nothing can change.
    pub read_only: bool,
    /// Whether a file that does not exist is created.
    pub create: bool,
    /// How long a statement waits for the lock of another core.
    pub busy_timeout: Duration,
    /// The pragmas of the program, which run after those of rt.
    pub pragmas: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        let Options { read_only, create, busy_timeout } = Options::default();
        Self { read_only, create, busy_timeout, pragmas: Vec::new() }
    }
}

/// Opens a file in WAL mode, or a database in memory for `:memory:`. The foreign keys count, as in the other databases.
///
/// # Errors
///
/// Any error of SQLite, a pragma whose name is not one, and a file system without the shared memory of WAL.
pub fn open(path: &Path, config: &Config) -> Result<Connection, Error> {
    let options = Options { read_only: config.read_only, create: config.create, busy_timeout: config.busy_timeout };
    let mut db = Connection::open(path, options)?;
    if !config.read_only && path != Path::new(":memory:") {
        enter_wal(&mut db, config.busy_timeout)?;
    }
    db.script("pragma foreign_keys = on")?;
    for (name, value) in &config.pragmas {
        if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
            return Err(error(MISUSE, &format!("{name:?} is not the name of a pragma")));
        }
        db.script(&format!("pragma {name} = '{}'", value.replace('\'', "''")))?;
    }
    Ok(db)
}

/// SQLite does not wait for the lock when two connections change the mode of a file at once, so this waits.
fn enter_wal(db: &mut Connection, busy_timeout: Duration) -> Result<(), Error> {
    let start = Instant::now();
    loop {
        match db.query("pragma journal_mode = wal", &[]) {
            Ok(mode) if mode == [[Stored::Text("wal".into())]] => return Ok(()),
            Ok(_) => return Err(error(ERROR, "the file system does not have what WAL needs")),
            Err(error) if error.primary() == BUSY && start.elapsed() < busy_timeout => std::thread::sleep(PAUSE),
            Err(error) => return Err(error),
        }
    }
}

fn error(code: i32, message: &str) -> Error {
    Error { code, message: message.to_owned(), offset: None }
}

/// A parameter as SQLite keeps it.
///
/// # Errors
///
/// [`Mismatch`] for a number that is not one, for a year of more than four digits, and for a list with one of them.
pub fn encode(value: &Value) -> Result<Stored, Mismatch> {
    Ok(match value {
        Value::Null => Stored::Null,
        Value::Bool(value) => Stored::Integer((*value).into()),
        Value::Int(value) => Stored::Integer(*value),
        // SQLite would keep `NULL` in its place.
        Value::Float(value) if !value.is_nan() => Stored::Real(*value),
        Value::Decimal(text) | Value::Text(text) | Value::Json(text) => Stored::Text(text.clone()),
        Value::Bytes(bytes) => Stored::Blob(bytes.clone()),
        Value::Timestamp(micros) => Stored::Text(moment(*micros)? + "Z"),
        Value::DateTime(micros) => Stored::Text(moment(*micros)?),
        Value::Date(days) => Stored::Text(date((*days).into())?),
        Value::Time(micros) if (0..DAY_MICROS).contains(micros) => Stored::Text(clock(*micros)),
        Value::Array(items) => Stored::Text(lists::text_of(items)?),
        Value::Float(_) | Value::Time(_) => return Err(Mismatch),
    })
}

fn date(days: i64) -> Result<String, Mismatch> {
    let (year, month, day) = civil_from_days(days);
    // The texts have the order of their dates while every year has four digits.
    if (0..=9999).contains(&year) { Ok(format!("{year:04}-{month:02}-{day:02}")) } else { Err(Mismatch) }
}

fn clock(micros: i64) -> String {
    let seconds = micros / SECOND;
    format!("{:02}:{:02}:{:02}.{:06}", seconds / 3600, seconds / 60 % 60, seconds % 60, micros % SECOND)
}

fn moment(micros: i64) -> Result<String, Mismatch> {
    Ok(format!("{}T{}", date(micros.div_euclid(DAY_MICROS))?, clock(micros.rem_euclid(DAY_MICROS))))
}

/// The values of a row in the order of the fields of a plan.
///
/// # Errors
///
/// Those of [`Plan::decode`].
pub fn decode(plan: &Plan, row: &[Stored]) -> Result<Vec<Value>, DecodeError> {
    plan.decode_as(|at, kind| read(row.get(at).ok_or(Mismatch)?, kind))
}

/// A value for a field of this type: SQLite does not know that a text is a date or a number.
pub(crate) fn read(value: &Stored, kind: &Kind) -> Result<Value, Mismatch> {
    let kind = if let Kind::Nullable(kind) = kind { kind } else { kind };
    Ok(match (value, kind) {
        (Stored::Null, _) => Value::Null,
        (Stored::Integer(value), _) => Value::Int(*value),
        (Stored::Real(value), _) => Value::Float(*value),
        (Stored::Blob(bytes), _) => Value::Bytes(bytes.clone()),
        (Stored::Text(text), Kind::Decimal | Kind::BigInt) if is_decimal(text) => Value::Decimal(text.clone()),
        (Stored::Text(text), Kind::Timestamp) => Value::Timestamp(read_moment(text, true).ok_or(Mismatch)?),
        (Stored::Text(text), Kind::PlainDateTime) => Value::DateTime(read_moment(text, false).ok_or(Mismatch)?),
        (Stored::Text(text), Kind::PlainDate) => {
            let days = read_date(text).and_then(|days| i32::try_from(days).ok());
            Value::Date(days.ok_or(Mismatch)?)
        }
        (Stored::Text(text), Kind::PlainTime) => Value::Time(read_clock(text).ok_or(Mismatch)?),
        (Stored::Text(text), _) => Value::Text(text.clone()),
    })
}

fn is_decimal(text: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let number = text.strip_prefix('-').unwrap_or(text);
    number.split_once('.').map_or_else(|| digits(number), |(whole, decimals)| digits(whole) && digits(decimals))
}

/// A number of exactly `length` digits.
fn number(text: &str, length: usize) -> Option<i64> {
    let is_right = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    is_right.then(|| text.parse().ok()).flatten()
}

fn read_date(text: &str) -> Option<i64> {
    let (year, rest) = text.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    let part = |text: &str| u8::try_from(number(text, 2)?).ok();
    days_from_civil(number(year, 4)?, part(month)?, part(day)?)
}

/// `HH:MM`, with seconds and up to six decimals of them.
fn read_clock(text: &str) -> Option<i64> {
    let (text, decimals) = text.split_once('.').unwrap_or((text, "0"));
    let mut parts = text.split(':');
    let (hour, minute) = (number(parts.next()?, 2)?, number(parts.next()?, 2)?);
    let second = parts.next().map_or(Some(0), |second| number(second, 2))?;
    let is_right = hour < 24 && minute < 60 && second < 60 && parts.next().is_none();
    let micros = number(&format!("{decimals:0<6}"), 6).filter(|_| is_right && !decimals.is_empty())?;
    Some(((hour * 60 + minute) * 60 + second) * SECOND + micros)
}

/// A date and a time. One of a moment can have its zone, and without one it is in UTC, as that of `current_timestamp`.
fn read_moment(text: &str, has_zone: bool) -> Option<i64> {
    let (date, rest) = text.split_once(['T', ' '])?;
    let (clock, ahead) = match rest.find(['Z', '+', '-']).filter(|_| has_zone).map(|at| rest.split_at(at)) {
        None => (rest, 0),
        Some((clock, "Z")) => (clock, 0),
        Some((clock, zone)) => {
            let offset = read_clock(&zone[1..])?;
            (clock, if zone.starts_with('-') { -offset } else { offset })
        }
    };
    Some(read_date(date)? * DAY_MICROS + read_clock(clock)? - ahead)
}
