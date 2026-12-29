//! The files of the records, and what the compiler does with them.

use std::fs;
use std::path::PathBuf;

use rtc_sql::check::{self, Problem};
use rtc_sql::infer::{Field, Unknown, row};
use rtc_sql::kinds::{Dialect, Kind, kinds_of};
use rtc_sql::records::{Column, Error, FOLDER, Record, Records, name_of};

fn column(name: &str, kind: &str, is_nullable: bool) -> Column {
    Column { name: name.into(), kind: kind.into(), is_nullable }
}

fn record(columns: Vec<Column>, parameters: &[&str]) -> Record {
    Record {
        text: "select id, \"name\" from users where id = $1".into(),
        dialect: Dialect::Postgres,
        version: "17.2".into(),
        parameters: parameters.iter().map(|kind| (*kind).to_owned()).collect(),
        columns,
    }
}

fn users() -> Record {
    record(vec![column("id", "bigint", false), column("name", "text", true)], &["bigint"])
}

fn field(name: &str, kind: Kind, is_nullable: bool) -> Field {
    Field { name: name.into(), kind, is_nullable }
}

/// A folder of this test, which is empty.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("rtc-sql-{name}"));
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder goes away");
    }
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

#[test]
fn a_record_is_a_file_that_a_person_reads() {
    let json = r#"{
  "format": 1,
  "database": "postgres",
  "version": "17.2",
  "query": "select id, \"name\" from users where id = $1",
  "parameters": [
    "bigint"
  ],
  "columns": [
    { "name": "id", "type": "bigint", "nullable": false },
    { "name": "name", "type": "text", "nullable": true }
  ]
}
"#;
    assert_eq!(users().to_json(), json);
    assert_eq!(Record::from_json(json.as_bytes()), Some(users()));
    let empty = record(vec![], &[]);
    assert_eq!(Record::from_json(empty.to_json().as_bytes()), Some(empty));
    for wrong in
        [json.replace("\"format\": 1", "\"format\": 2"), json.replace("postgres", "oracle"), json.replace("false", "0")]
    {
        assert_eq!(Record::from_json(wrong.as_bytes()), None);
    }
}

#[test]
fn the_name_of_a_record_is_of_its_text_and_its_database() {
    let name = name_of(Dialect::Postgres, "select 1");
    assert_eq!((name.len(), &name), (32, &name_of(Dialect::Postgres, "select 1")));
    assert_ne!(name, name_of(Dialect::MySql, "select 1"));
    assert_ne!(name, name_of(Dialect::Postgres, "select  1"));
}

#[test]
fn the_folder_has_the_records_of_the_program_and_no_other() {
    let project = folder("folder");
    assert!(Records::read(&project).expect("no records").is_empty());
    let mut records = Records::default();
    records.add(users());
    let old = Record { text: "select 1".into(), ..record(vec![], &[]) };
    records.add(old.clone());
    assert_eq!(records.write(&project, "a1").expect("they are written"), 3);
    assert_eq!(Records::read(&project).expect("the records"), records);
    assert_eq!(records.write(&project, "a1").expect("they are written"), 0, "nothing changed");
    assert_eq!(Records::migrations(&project).expect("the hash"), "a1");
    assert_eq!(records.find("select 1"), Some(&old));
    assert_eq!(records.find("select 2"), None);
    let note = project.join(FOLDER).join("notes.md");
    fs::write(&note, "of a person").expect("a note");
    let mut fewer = Records::default();
    fewer.add(users());
    assert_eq!(fewer.write(&project, "b2").expect("they are written"), 2);
    assert_eq!(Records::read(&project).expect("the records"), fewer);
    assert!(note.exists());
}

#[test]
fn a_file_that_is_no_record_is_an_error() {
    let project = folder("malformed");
    fs::create_dir_all(project.join(FOLDER)).expect("a folder");
    let path = project.join(FOLDER).join(format!("{}.json", users().name()));
    for text in ["{", "{}", &users().to_json().replace("users", "others")] {
        fs::write(&path, text).expect("a file");
        assert!(matches!(Records::read(&project), Err(Error::Malformed(found)) if found == path), "{text}");
    }
}

#[test]
fn the_row_of_a_query_has_the_types_of_its_columns() {
    let expected = vec![field("id", Kind::I64, false), field("name", Kind::String, true)];
    assert_eq!(row(&users()), Ok(expected));
    let other = record(vec![column("place", "point", false)], &[]);
    assert_eq!(row(&other), Err(Unknown::Kind("place".into())));
    let twice = record(vec![column("id", "bigint", false), column("id", "text", false)], &[]);
    assert_eq!(row(&twice), Err(Unknown::Twice("id".into())));
}

#[test]
fn a_row_type_is_checked_against_the_columns() {
    let good = [field("name", Kind::String, true), field("id", Kind::I64, false)];
    assert_eq!(check::row(&users(), &good), []);
    let lacks = check::row(&users(), &good[1..]);
    assert_eq!(lacks, [Problem::Lacks("name".into())]);
    assert_eq!(lacks[0].to_string(), "The row type lacks `name`, which the query gives.");
    let wrong = [field("id", Kind::I32, false), field("name", Kind::String, false), field("nmae", Kind::String, true)];
    let messages: Vec<String> = check::row(&users(), &wrong).iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [
            "The column `id` is `bigint`, which a field of type `i32` does not hold.",
            "The column `name` can be null, and its field cannot.",
            "The query gives no column `nmae`.",
        ]
    );
    let twice = record(vec![column("id", "bigint", false), column("id", "bigint", false)], &[]);
    assert_eq!(check::row(&twice, &good[1..]), [Problem::Twice("id".into())]);
    let unknown = record(vec![column("id", "point", false)], &[]);
    assert_eq!(check::row(&unknown, &good[1..]), [], "the driver says it when it runs");
}

#[test]
fn a_parameter_is_checked_against_what_the_query_wants() {
    let query = record(vec![], &["bigint", "text", "timestamp with time zone", "integer[]", "jsonb", "point"]);
    let list = |kind| Some(Kind::Array(Box::new(kind)));
    let good = [
        Some(Kind::F64),
        Some(Kind::String),
        Some(Kind::Timestamp),
        list(Kind::I64),
        Some(Kind::Json),
        Some(Kind::I32),
    ];
    assert_eq!(check::parameters(&query, &good), []);
    assert_eq!(check::parameters(&query, &[None, None, None, None, None, None]), []);
    let wrong = [Some(Kind::String), Some(Kind::I64), Some(Kind::Bytes), list(Kind::String), Some(Kind::Boolean), None];
    let problems = check::parameters(&query, &wrong);
    assert_eq!(problems.len(), 5);
    assert_eq!(problems[0].to_string(), "The parameter 1 is `string`, and the query wants `bigint`.");
    let sqlite = Record { dialect: Dialect::Sqlite, ..record(vec![], &["integer", "text", ""]) };
    let values = [Some(Kind::Boolean), list(Kind::I64), Some(Kind::Bytes)];
    assert_eq!(check::parameters(&sqlite, &values), []);
}

#[test]
fn the_types_of_the_databases_are_those_of_the_contract() {
    let first = |dialect, name: &str| kinds_of(dialect, name).map(|kinds| kinds[0].to_string());
    let cases = [
        (Dialect::Postgres, "numeric(10,2)", "decimal"),
        (Dialect::Postgres, "timestamp without time zone", "PlainDateTime"),
        (Dialect::Postgres, "text[]", "string[]"),
        (Dialect::MySql, "tinyint(1)", "boolean"),
        (Dialect::MySql, "tinyint(4)", "i32"),
        (Dialect::MySql, "int unsigned", "i64"),
        (Dialect::MySql, "BIGINT(20) UNSIGNED", "bigint"),
        (Dialect::MySql, "decimal(65,0)", "decimal"),
        (Dialect::Sqlite, "INTEGER", "i64"),
        (Dialect::Sqlite, "varchar(10)", "string"),
        (Dialect::Sqlite, "double precision", "f64"),
    ];
    for (dialect, name, kind) in cases {
        assert_eq!(first(dialect, name).as_deref(), Some(kind), "{name}");
    }
    assert_eq!((first(Dialect::Sqlite, ""), first(Dialect::Postgres, "point[]")), (None, None));
}
