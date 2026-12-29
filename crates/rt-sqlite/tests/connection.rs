//! A connection to SQLite, with databases in memory and in files.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rt_sqlite::{Column, Connection, Error, Options, Value};

const CONSTRAINT: i32 = 19;
const BUSY: i32 = 5;
const READ_ONLY: i32 = 8;
const CANNOT_OPEN: i32 = 14;
const MISUSE: i32 = 21;
const NOT_A_DATABASE: i32 = 26;
const SHORT: Duration = Duration::from_millis(1);

/// A folder of a test, which goes away with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("sqlite-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the folder goes away");
    }
}

fn memory() -> Connection {
    Connection::open(Path::new(":memory:"), Options::default()).expect("a database")
}

fn open(path: &Path) -> Connection {
    Connection::open(path, Options::default()).expect("a database")
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

#[test]
fn it_is_the_pinned_release() {
    let mut db = memory();
    let source = "2026-12-07 14:18:39 c63252be05c68d554991a6c822b67595ea358916c16f2c27d1c611000e56a985";
    assert_eq!(
        db.query("select sqlite_version(), sqlite_source_id()", &[]),
        Ok(vec![vec![text("3.55.0"), text(source)]])
    );
    let options = db.query("select compile_options from pragma_compile_options", &[]).expect("the options");
    for option in
        ["THREADSAFE=1", "DQS=0", "OMIT_LOAD_EXTENSION", "ENABLE_FTS5", "ENABLE_RTREE", "ENABLE_COLUMN_METADATA"]
    {
        assert!(options.contains(&vec![text(option)]), "{option}");
    }
    assert_eq!(db.query("pragma trusted_schema", &[]), Ok(vec![vec![Value::Integer(0)]]));
}

#[test]
fn a_value_goes_and_comes_back() {
    let mut db = memory();
    for value in [
        Value::Null,
        Value::Integer(i64::MIN),
        Value::Integer(i64::MAX),
        Value::Real(-0.1),
        Value::Real(f64::INFINITY),
        text(""),
        text("ñ\0🦀"),
        Value::Blob(vec![]),
        Value::Blob(vec![0, 255]),
        Value::Blob(vec![7; 1 << 20]),
    ] {
        assert_eq!(db.query("select ?", std::slice::from_ref(&value)), Ok(vec![vec![value]]));
    }
    // SQLite has no `NaN`, and another program can write a text that is not UTF-8.
    assert_eq!(db.query("select ?", &[Value::Real(f64::NAN)]), Ok(vec![vec![Value::Null]]));
    assert_eq!(db.query("select cast(x'ff' as text)", &[]), Ok(vec![vec![Value::Blob(vec![255])]]));
}

#[test]
fn the_rows_come_one_after_another() {
    let mut db = memory();
    db.script("create table t (id integer primary key, name text not null); insert into t values (1, 'a'), (2, 'b')")
        .expect("a script");
    let mut statement =
        db.prepare("select id, name as other, id + 1 from t where id >= ? -- all").expect("a statement");
    let column = |name: &str, origin: Option<&str>, kind: Option<&str>| Column {
        name: name.into(),
        kind: kind.map(str::to_owned),
        table: kind.map(|_| "t".to_owned()),
        origin: origin.map(str::to_owned),
    };
    assert_eq!(
        statement.columns(),
        [
            column("id", Some("id"), Some("INTEGER")),
            column("other", Some("name"), Some("TEXT")),
            column("id + 1", None, None)
        ]
    );
    assert_eq!(statement.parameters(), 1);
    for first in [1, 2, 1] {
        db.bind(&mut statement, &[Value::Integer(first)]).expect("the parameters");
        for id in first..=2 {
            let name = if id == 1 { "a" } else { "b" };
            let row = vec![Value::Integer(id), text(name), Value::Integer(id + 1)];
            assert_eq!(db.next_row(&mut statement), Ok(Some(row)));
        }
        assert_eq!(db.next_row(&mut statement), Ok(None));
    }
    db.finish(statement);
    assert_eq!(db.prepare("create table u (a)").expect("a statement").columns(), []);
}

#[test]
fn the_changes_are_counted() {
    let mut db = memory();
    db.script("create table t (id integer primary key, a)").expect("a script");
    assert_eq!((db.last_insert_id(), db.total_changes()), (0, 0));
    db.query("insert into t (a) values (?), (?)", &[Value::Null, Value::Null]).expect("two rows");
    assert_eq!((db.changes(), db.total_changes(), db.last_insert_id()), (2, 2, 2));
    db.query("update t set a = 1 where id = 1", &[]).expect("a row");
    db.query("select 1", &[]).expect("a row");
    assert_eq!((db.changes(), db.total_changes()), (1, 3));
    db.script("begin").expect("a transaction");
    assert!(db.is_in_transaction());
    db.script("rollback").expect("no transaction");
    assert!(!db.is_in_transaction());
}

#[test]
fn an_error_has_its_code_and_its_place() {
    let mut db = memory();
    db.script("create table t (a unique); insert into t values (1)").expect("a script");
    let error = db.query("insert into t values (1)", &[]).expect_err("it is there");
    assert_eq!((error.code, error.primary()), (2067, CONSTRAINT));
    assert_eq!(error.to_string(), "UNIQUE constraint failed: t.a (2067)");
    assert_eq!(db.query("select b from t", &[]).expect_err("no column").offset, Some(7));
    assert_eq!(db.query("select \"b\" from t", &[]).expect_err("no text").offset, Some(7));
    let error = db.script("insert into t values (2);\nselect c from t").expect_err("no column");
    assert_eq!((error.offset, db.total_changes()), (Some(33), 2), "the one before it ran");
    assert_eq!(db.script("insert into t values (2)").expect_err("it is there").primary(), CONSTRAINT);
    for (sql, parameters, message) in [
        ("", &[][..], "the query is empty"),
        (" -- nothing", &[], "the query is empty"),
        ("select 1; select 2", &[], "the query has several statements"),
        ("select 1\0", &[], "the query has a zero"),
        ("select ?, ?", &[Value::Null], "the query has 2 parameters, and 1 were given"),
        ("select 1", &[Value::Null], "the query has 0 parameters, and 1 were given"),
    ] {
        let expected = Error { code: MISUSE, message: message.into(), offset: None };
        assert_eq!(db.query(sql, parameters), Err(expected), "{sql:?}");
    }
    assert_eq!(db.query("select 1; -- the end", &[]), Ok(vec![vec![Value::Integer(1)]]));
    assert_eq!(db.script(" -- nothing"), Ok(()));
    assert!(db.query("select load_extension('x')", &[]).is_err());
}

#[test]
fn a_statement_is_of_its_connection() {
    let mut db = memory();
    let other = memory();
    let mut statement = db.prepare("select ?").expect("a statement");
    let message = "the statement is of another connection (21)";
    assert_eq!(other.bind(&mut statement, &[Value::Null]).expect_err("another one").to_string(), message);
    assert_eq!(other.next_row(&mut statement).expect_err("another one").to_string(), message);
    let mut other = other;
    other.finish(statement);
    assert_eq!(other.query("select ?", &[Value::Integer(1)]), Ok(vec![vec![Value::Integer(1)]]));
    // One that is left ends after its connection, and in another thread.
    let mut statement = db.prepare("select 1").expect("a statement");
    db.next_row(&mut statement).expect("a row");
    std::thread::spawn(move || drop(db)).join().expect("it closes");
    assert_eq!(statement.columns().len(), 1);
    std::thread::spawn(move || drop(statement)).join().expect("it ends");
}

#[test]
fn a_statement_that_comes_back_starts_again() {
    let mut db = memory();
    let mut statement = db.prepare("select ?").expect("a statement");
    db.bind(&mut statement, &[Value::Integer(1)]).expect("the parameters");
    db.next_row(&mut statement).expect("a row");
    db.finish(statement);
    let mut statement = db.prepare("select ?").expect("a statement");
    assert_eq!(db.next_row(&mut statement), Ok(Some(vec![Value::Null])), "without the parameters of before");
    for at in 0..300 {
        assert_eq!(db.query(&format!("select {at}"), &[]), Ok(vec![vec![Value::Integer(at)]]));
    }
    assert_eq!(format!("{db:?}").matches("Prepared").count(), 256, "it does not keep them all");
}

#[test]
fn a_file_opens_as_the_options_say() {
    let folder = Folder::new("options");
    let path = folder.file("ñ.db");
    let only = Options { create: false, ..Options::default() };
    assert_eq!(Connection::open(&path, only).expect_err("it is not there").primary(), CANNOT_OPEN);
    open(&path).script("create table t (a); insert into t values (1)").expect("a script");
    let mut db = Connection::open(&path, only).expect("it is there");
    db.script("insert into t values (2)").expect("a row");
    let mut db = Connection::open(&path, Options { read_only: true, ..Options::default() }).expect("it is there");
    assert_eq!(db.query("select count(*) from t", &[]), Ok(vec![vec![Value::Integer(2)]]));
    assert_eq!(db.script("insert into t values (3)").expect_err("nothing changes").primary(), READ_ONLY);
    assert_eq!(Connection::open(Path::new("a\0b"), only).expect_err("a zero").to_string(), "the path has a zero (21)");
    let other = folder.file("other");
    std::fs::write(&other, "it is another kind of file, and it is not empty").expect("a file");
    assert_eq!(open(&other).query("select * from t", &[]).expect_err("a text").primary(), NOT_A_DATABASE);
}

#[test]
fn one_connection_writes_and_the_others_read() {
    let folder = Folder::new("wal");
    let path = folder.file("a.db");
    let mut writer = open(&path);
    assert_eq!(writer.query("pragma journal_mode = wal", &[]), Ok(vec![vec![text("wal")]]));
    writer.script("create table t (a); begin immediate; insert into t values (1)").expect("a script");
    let short = Options { busy_timeout: SHORT, ..Options::default() };
    let mut other = Connection::open(&path, short).expect("a database");
    assert_eq!(other.query("select count(*) from t", &[]), Ok(vec![vec![Value::Integer(0)]]));
    assert_eq!(other.script("insert into t values (2)").expect_err("the other one writes").primary(), BUSY);
    let waits = std::thread::spawn({
        let path = path.clone();
        move || open(&path).script("insert into t values (3)")
    });
    std::thread::sleep(Duration::from_millis(50));
    writer.script("commit").expect("the row stays");
    assert_eq!(waits.join().expect("a thread"), Ok(()), "it waited for the lock");
    assert_eq!(other.query("select sum(a) from t", &[]), Ok(vec![vec![Value::Integer(4)]]));
}

#[test]
fn a_backup_is_whole() {
    let folder = Folder::new("backup");
    let mut db = memory();
    let numbers = "with recursive n(a) as (select 1 union all select a + 1 from n where a < 1000)";
    db.script(&format!("create table t (a); {numbers} insert into t select a from n")).expect("a script");
    let path = folder.file("copy.db");
    open(&path).script("create table old (a)").expect("a script");
    db.backup(&path, SHORT).expect("a copy");
    let mut copy = open(&path);
    assert_eq!(copy.query("select sum(a) from t", &[]), Ok(vec![vec![Value::Integer(500_500)]]));
    assert_eq!(copy.query("select name from sqlite_schema", &[]), Ok(vec![vec![text("t")]]));
    assert_eq!(copy.query("pragma integrity_check", &[]), Ok(vec![vec![text("ok")]]));
    copy.script("begin immediate").expect("a lock");
    db.script("insert into t values (1)").expect("a row");
    assert_eq!(db.backup(&path, SHORT).expect_err("another one writes").primary(), BUSY);
    copy.script("commit").expect("no lock");
    assert_eq!(copy.query("select sum(a) from t", &[]), Ok(vec![vec![Value::Integer(500_500)]]), "its old content");
    assert_eq!(db.backup(&folder.file("no/copy.db"), SHORT).expect_err("no folder").primary(), CANNOT_OPEN);
}
