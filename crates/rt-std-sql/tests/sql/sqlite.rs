//! SQLite: its files, and the values that go as texts.

use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::time::{Duration, Instant};

use rt_sqlite::{Connection, Options, Value as Stored};
use rt_std_sql::decode::{Field, Kind, Plan, Reason};
use rt_std_sql::sqlite::{Config, decode, encode, open};
use rt_std_sql::value::{Mismatch, Value};

const DAY: i64 = 86_400_000_000;

/// A file of a test, which goes away with it.
struct File(PathBuf);

impl File {
    fn new(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("sql-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        Self(folder.join("a.db"))
    }
}

impl Drop for File {
    fn drop(&mut self) {
        std::fs::remove_dir_all(self.0.parent().expect("a folder")).expect("it goes away");
    }
}

fn stored(text: &str) -> Stored {
    Stored::Text(text.into())
}

fn read(value: Stored, kind: Kind) -> Result<Value, Reason> {
    let plan = Plan::new([Field { name: "a".into(), kind }].into(), &["a"]).expect("a plan");
    decode(&plan, &[value]).map(|mut row| row.remove(0)).map_err(|error| error.reason)
}

#[test]
fn a_file_is_in_wal_mode() {
    let file = File::new("wal");
    let mut db = open(&file.0, &Config::default()).expect("a database");
    let mut one = |pragma: &str| db.query(&format!("pragma {pragma}"), &[]).expect("a row").remove(0).remove(0);
    assert_eq!(
        (one("journal_mode"), one("foreign_keys"), one("busy_timeout")),
        (stored("wal"), Stored::Integer(1), Stored::Integer(5000))
    );
    db.script("create table t (a)").expect("a table");
    let mut reader = open(&file.0, &Config { read_only: true, ..Config::default() }).expect("a database");
    assert_eq!(reader.query("select * from t", &[]), Ok(vec![]));
    assert_eq!(reader.script("drop table t").expect_err("nothing changes").primary(), 8);
    assert!(open(Path::new(":memory:"), &Config::default()).is_ok());
    let missing = file.0.with_file_name("b.db");
    assert_eq!(open(&missing, &Config { create: false, ..Config::default() }).expect_err("no file").primary(), 14);
}

#[test]
fn the_pragmas_of_the_program_come_last() {
    let with = |name: &str, value: &str| {
        open(Path::new(":memory:"), &Config { pragmas: vec![(name.into(), value.into())], ..Config::default() })
    };
    let mut db = with("foreign_keys", "off").expect("a database");
    assert_eq!(db.query("pragma foreign_keys", &[]), Ok(vec![vec![Stored::Integer(0)]]));
    let mut db = with("cache_size", "-500").expect("a database");
    assert_eq!(db.query("pragma cache_size", &[]), Ok(vec![vec![Stored::Integer(-500)]]));
    let mut db = with("user_version", "1'; create table t (a); --").expect("a value is always a text");
    assert_eq!(db.query("select name from sqlite_schema", &[]), Ok(vec![]));
    for name in ["", "a b", "x; drop"] {
        assert_eq!(
            with(name, "1").expect_err("no pragma").to_string(),
            format!("{name:?} is not the name of a pragma (21)")
        );
    }
}

#[test]
fn every_type_goes_and_comes_back() {
    let text = |text: &str| Value::Text(text.into());
    let mut db = open(Path::new(":memory:"), &Config::default()).expect("a database");
    for (value, kind, expected) in [
        (Value::Bool(true), Kind::Boolean, Stored::Integer(1)),
        (Value::Int(-1), Kind::I32, Stored::Integer(-1)),
        (Value::Float(0.5), Kind::F64, Stored::Real(0.5)),
        (Value::Decimal("-1.50".into()), Kind::Decimal, stored("-1.50")),
        (Value::Decimal("7".into()), Kind::BigInt, stored("7")),
        (text("1.5"), Kind::String, stored("1.5")),
        (Value::Bytes(vec![0, 255]), Kind::Bytes, Stored::Blob(vec![0, 255])),
        (Value::Timestamp(-1), Kind::Timestamp, stored("1969-12-31T23:59:59.999999Z")),
        (Value::DateTime(14_899 * DAY), Kind::PlainDateTime, stored("2010-10-17T00:00:00.000000")),
        (Value::Date(-719_528), Kind::PlainDate, stored("0000-01-01")),
        (Value::Date(2_932_896), Kind::PlainDate, stored("9999-12-31")),
        (Value::Time(DAY - 1), Kind::PlainTime, stored("23:59:59.999999")),
        (Value::Json("[1]".into()), Kind::Json, stored("[1]")),
        (Value::Null, Kind::Nullable(Box::new(Kind::PlainDate)), Stored::Null),
        (Value::Date(0), Kind::Nullable(Box::new(Kind::PlainDate)), stored("1970-01-01")),
    ] {
        let kept = encode(&value).expect("a value");
        assert_eq!(kept, expected);
        let back = db.query("select ?", &[kept]).expect("a row").remove(0).remove(0);
        assert_eq!(read(back, kind), Ok(value));
    }
    let wrong = [
        Value::Float(f64::NAN),
        Value::Time(-1),
        Value::Time(DAY),
        Value::Array(vec![Value::Time(-1)]),
        Value::Date(2_932_897),
        Value::Date(-719_529),
        Value::Timestamp(i64::MAX),
        Value::DateTime(i64::MIN),
    ];
    for value in wrong {
        assert_eq!(encode(&value), Err(Mismatch), "{value:?}");
    }
}

#[test]
fn a_date_of_another_program_is_read_too() {
    let day = 14_899 * DAY;
    for (text, micros) in [
        ("2010-10-17 01:02:03", day + 3_723_000_000),
        ("2010-10-17T01:02", day + 3_720_000_000),
        ("2010-10-17T01:02:03.5Z", day + 3_723_500_000),
        ("2010-10-17T02:00:00+02:00", day),
        ("2010-10-16T22:30:00-01:30", day),
    ] {
        assert_eq!(read(stored(text), Kind::Timestamp), Ok(Value::Timestamp(micros)), "{text}");
    }
    let mut db = open(Path::new(":memory:"), &Config::default()).expect("a database");
    let now = db.query("select current_timestamp", &[]).expect("a row").remove(0).remove(0);
    assert!(matches!(read(now, Kind::Timestamp), Ok(Value::Timestamp(micros)) if micros > day));
    assert_eq!(read(stored("08:30"), Kind::PlainTime), Ok(Value::Time(30_600_000_000)));
}

fn is_refused(kind: &Kind, texts: &[&str]) {
    for text in texts {
        assert_eq!(read(stored(text), kind.clone()), Err(Reason::Mismatch), "{text:?} {kind:?}");
    }
}

#[test]
fn a_text_that_is_not_a_date_or_a_time_is_an_error() {
    is_refused(&Kind::Timestamp, &["", "2010-10-17", "2010-10-17T", "2010-10-17T01:02:03+", "2010-10-17T01:02:03Zx"]);
    is_refused(&Kind::Timestamp, &["2010-10-17T01:02:03+ñ", "infinity"]);
    is_refused(&Kind::PlainDateTime, &["2010-10-17T01:02:03Z", "2010-10-17T01:02:03+01:00", "2010-02-30T00:00"]);
    is_refused(&Kind::PlainDate, &["", "2010", "2010-10", "2010-10-1", "10-10-17", "2010-13-01", "2010-10-17-1"]);
    is_refused(&Kind::PlainDate, &["+010-10-17", "2010-10-17T00:00"]);
    is_refused(&Kind::PlainTime, &["", "8:30", "24:00", "00:60", "00:00:60", "00:00:00:00", "ñ"]);
    is_refused(&Kind::PlainTime, &["00:00:00.", "00:00:00.1234567", "00:00:00.x"]);
}

#[test]
fn a_text_that_is_not_a_number_is_an_error() {
    is_refused(&Kind::Decimal, &["", "-", ".", "1.", ".5", "1e3", "NaN", "--1", "1.2.3"]);
    is_refused(&Kind::BigInt, &["1.5", "x"]);
    is_refused(&Kind::I32, &["1"]);
    is_refused(&Kind::Bytes, &["a"]);
    assert_eq!(read(Stored::Null, Kind::Timestamp), Err(Reason::Null));
    let plan = Plan::new([Field { name: "a".into(), kind: Kind::I32 }].into(), &["a"]).expect("a plan");
    assert_eq!(decode(&plan, &[]).expect_err("no value").reason, Reason::Mismatch);
}

#[test]
fn every_core_opens_a_new_file_at_once() {
    for round in 0..20 {
        let file = File::new(&format!("cores-{round}"));
        let start = Barrier::new(8);
        std::thread::scope(|scope| {
            for core in 0..8 {
                let (start, path) = (&start, &file.0);
                scope.spawn(move || {
                    start.wait();
                    let mut db = open(path, &Config::default()).expect("a database");
                    db.script("create table if not exists t (a)").expect("a table");
                    db.query("insert into t values (?)", &[Stored::Integer(core)]).expect("a row");
                });
            }
        });
        let mut db = open(&file.0, &Config::default()).expect("a database");
        assert_eq!(db.query("select count(*) from t", &[]), Ok(vec![vec![Stored::Integer(8)]]));
    }
}

#[test]
fn a_file_that_is_not_in_wal_mode_can_be_read() {
    let file = File::new("rollback");
    let mut other = Connection::open(&file.0, Options::default()).expect("a database");
    other.script("create table t (a)").expect("a table");
    let mut db = open(&file.0, &Config { read_only: true, ..Config::default() }).expect("a database");
    assert_eq!(db.query("pragma journal_mode", &[]), Ok(vec![vec![stored("delete")]]));
}

#[test]
fn a_file_of_another_thing_fails_at_once() {
    let file = File::new("text");
    std::fs::write(&file.0, "a text that is longer than the header of a database. ".repeat(4)).expect("a file");
    let start = Instant::now();
    assert_eq!(open(&file.0, &Config::default()).expect_err("no database").primary(), 26);
    assert!(start.elapsed() < Config::default().busy_timeout);
}

#[test]
fn a_file_that_stays_locked_is_an_error() {
    let file = File::new("locked");
    let mut other = Connection::open(&file.0, Options::default()).expect("a database");
    other.script("create table t (a); begin exclusive").expect("a lock");
    let wait = Duration::from_millis(30);
    let start = Instant::now();
    let error = open(&file.0, &Config { busy_timeout: wait, ..Config::default() }).expect_err("a lock");
    assert_eq!(error.primary(), 5);
    assert!(start.elapsed() >= wait);
}
