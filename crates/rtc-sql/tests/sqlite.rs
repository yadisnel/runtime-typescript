//! `rt sql` against SQLite, which needs no server.

use std::fs;
use std::path::PathBuf;

use rtc_sql::diff::statements;
use rtc_sql::kinds::Dialect;
use rtc_sql::migrations::{self, Error};
use rtc_sql::records::Column;
use rtc_sql::schema::types_of;
use rtc_sql::scratch::Scratch as _;
use rtc_sql::sqlite::Sqlite;

const TABLES: &str = "create table users (id integer primary key, name text not null, email text, born date);
create table posts (id integer primary key, author integer not null references users (id), text text not null);";

fn scratch(text: &str) -> Sqlite {
    let mut db = Sqlite::new().expect("a database");
    db.migrate(text).expect("the migrations");
    db
}

fn column(name: &str, kind: &str, is_nullable: bool) -> Column {
    Column { name: name.into(), kind: kind.into(), is_nullable }
}

/// An empty folder of this test.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("rtc-sql-lite-{name}"));
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder goes away");
    }
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

#[test]
fn a_query_has_the_columns_of_its_tables() {
    let mut db = scratch(TABLES);
    let record = db.describe("select id, name, email as mail, count(*) as c from users where id = ?").expect("a query");
    let expected = [
        column("id", "INTEGER", false),
        column("name", "TEXT", false),
        column("mail", "TEXT", true),
        column("c", "", false),
    ];
    assert_eq!(record.columns, expected);
    assert_eq!((record.parameters, record.dialect), (vec![String::new()], Dialect::Sqlite));
    // The database did not run it.
    assert_eq!(db.describe("insert into users (name) values (?) returning id").expect("a query").columns.len(), 1);
    assert_eq!(db.describe("select * from users").expect("a query").columns.len(), 4);
}

#[test]
fn an_outer_join_makes_its_columns_nullable() {
    let mut db = scratch(TABLES);
    let query = "select u.name, p.text from users u left join posts p on p.author = u.id";
    let columns = db.describe(query).expect("a query").columns;
    assert_eq!(columns, [column("name", "TEXT", false), column("text", "TEXT", true)]);
}

#[test]
fn a_wrong_query_says_where() {
    let refused = scratch(TABLES).describe("select nam from users").expect_err("no column");
    assert_eq!((refused.message.as_str(), refused.offset), ("no such column: nam", Some(7)));
}

#[test]
fn each_table_has_the_type_of_its_rows() {
    let mut db =
        scratch("create table \"day-logs\" (id integer primary key, \"at time\" timestamp not null, raw blob, x);");
    let types = types_of(&db.tables().expect("the tables"), Dialect::Sqlite);
    let expected = "// Written by `rt sql schema` from `migrations/`.\n
import type { Bytes } from \"rt:bytes\";
import type { Timestamp } from \"rt:time\";\n
/** A row of `day-logs`. */
export interface DayLogs {
  id: i64;
  \"at time\": Timestamp;
  raw: Bytes | null;
  x: unknown;
}\n";
    assert_eq!(types, expected);
}

#[test]
fn the_difference_takes_one_schema_to_the_other() {
    let index = "create index by_author on posts (author);";
    let targets = [
        // Another column at the end.
        format!("{TABLES}{index}").replace("born date", "born date, age integer not null default 0"),
        // A column that goes away, another rule and a trigger.
        format!("{TABLES}{index}create trigger t after insert on posts begin select 1; end;")
            .replace("email text, ", "")
            .replace("name text not null", "name text not null check (name <> '')"),
        // A table less and a view.
        "create table users (id integer primary key, name text not null, email text, born date);
         create view names as select name from users;"
            .to_owned(),
        String::new(),
    ];
    let from = format!("{TABLES}{index}create view old as select id from users;");
    for target in &targets {
        for (one, other) in [(&from, target), (target, &from)] {
            let mut db = scratch(one);
            db.migrate("insert into users (id, name) values (1, 'ada')").ok();
            let to = scratch(other).definitions().expect("the target");
            let text = statements(&db.definitions().expect("the start"), &to);
            db.migrate(&text).unwrap_or_else(|refused| panic!("{refused}: {text}"));
            let left = statements(&db.definitions().expect("the end"), &to);
            assert_eq!(left, "", "{text}");
        }
    }
    let same = scratch(&TABLES.to_uppercase().replace("  ", " ")).definitions().expect("the same");
    assert_eq!(statements(&scratch(TABLES).definitions().expect("the start"), &same), "");
}

#[test]
fn a_column_at_the_end_needs_no_new_table() {
    let to = scratch(&TABLES.replace("born date", "born date, age integer")).definitions().expect("the target");
    let from = scratch(TABLES).definitions().expect("the start");
    assert_eq!(statements(&from, &to), "alter table \"users\" add column age integer;\n");
}

#[test]
fn the_migrations_go_in_the_order_of_their_numbers() {
    let folder = folder("migrations");
    assert_eq!(migrations::read(&folder.join("none")).expect("no folder"), []);
    let first = migrations::write(&folder, &[], "users", ("select 1;\n", "")).expect("a migration");
    assert_eq!(first, ["0001_users.sql", "0001_users.down.sql"]);
    fs::write(folder.join("10000_last.sql"), "select 3;").expect("a file");
    fs::write(folder.join("0002_next.sql"), "select 2;").expect("a file");
    fs::write(folder.join("README.md"), "x").expect("a file");
    let all = migrations::read(&folder).expect("the migrations");
    assert_eq!(all.iter().map(|one| one.version).collect::<Vec<_>>(), [1, 2, 10_000]);
    let next = migrations::write(&folder, &all, "more", ("", "")).expect("a migration");
    assert_eq!(next[0], "10001_more.sql");
    fs::write(folder.join("00002_same.sql"), "").expect("a file");
    assert!(matches!(migrations::read(&folder), Err(Error::Twice(..))));
    fs::write(folder.join("users.sql"), "").expect("a file");
    assert!(matches!(migrations::read(&folder), Err(Error::Name(_))));
    assert!(migrations::is_name("add-users_2") && !migrations::is_name("a b") && !migrations::is_name(""));
}
