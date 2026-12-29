//! The scratch databases of the servers, over a connection that has the answers ready.

use rtc_sql::diff::postgres::Column as Kept;
use rtc_sql::diff::{Definition, Schema};
use rtc_sql::kinds::Dialect;
use rtc_sql::records::Column;
use rtc_sql::scratch::{Refused, Scratch, Table, TableColumn};
use rtc_sql::servers::{Connection, Described, Server, Shape};

/// Gives the rows of each query in their order, and keeps what it was asked.
#[derive(Default)]
struct Script {
    described: Described,
    rows: Vec<Vec<Vec<String>>>,
    asked: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl Connection for Script {
    fn script(&mut self, text: &str) -> Result<(), Refused> {
        self.asked.borrow_mut().push(text.to_owned());
        Ok(())
    }

    fn describe(&mut self, _: &str) -> Result<Described, Refused> {
        Ok(self.described.clone())
    }

    fn rows(&mut self, text: &str) -> Result<Vec<Vec<String>>, Refused> {
        self.asked.borrow_mut().push(text.to_owned());
        Ok(self.rows.remove(0))
    }
}

fn rows(all: &[&[&str]]) -> Vec<Vec<String>> {
    all.iter().map(|row| row.iter().map(|cell| (*cell).to_owned()).collect()).collect()
}

fn column(name: &str, kind: &str, is_nullable: bool) -> Column {
    Column { name: name.into(), kind: kind.into(), is_nullable }
}

#[test]
fn postgres_gives_the_names_of_the_types_and_what_can_be_null() {
    let shape = |name: &str, kind, table, place| Shape::Postgres(name.into(), kind, table, place);
    let columns = vec![shape("id", 20, 900, 1), shape("city", 25, 901, 2), shape("n", 20, 0, 0)];
    let found = [
        &["integer", "", "false"][..],
        &["bigint", "users", "false"],
        &["text", "homes", "false"],
        &["bigint", "", "false"],
    ];
    let script = Script {
        described: Described { parameters: vec![23], columns },
        rows: vec![rows(&[&["17.2"]]), rows(&found)],
        ..Script::default()
    };
    let asked = script.asked.clone();
    let mut db = Server::new(script, Dialect::Postgres).expect("a database");
    let text = "select id, city, 1 as n from users left join homes on true where id = $1";
    let record = db.describe(text).expect("a record");
    assert_eq!((record.version.as_str(), record.dialect, record.text.as_str()), ("17.2", Dialect::Postgres, text));
    assert_eq!(record.parameters, ["integer"]);
    // The join may find no home, whatever its table declares.
    assert_eq!(
        record.columns,
        [column("id", "bigint", false), column("city", "text", true), column("n", "bigint", false)]
    );
    let values = "(values (0, 23::oid, 0::oid, 0::int2), (1, 20::oid, 900::oid, 1::int2), \
                  (2, 25::oid, 901::oid, 2::int2), (3, 20::oid, 0::oid, 0::int2))";
    assert!(asked.borrow()[1].contains(values), "{}", asked.borrow()[1]);
}

#[test]
fn a_statement_without_types_asks_the_catalog_nothing() {
    let script = Script { rows: vec![rows(&[&["17.2"]])], ..Script::default() };
    let record = Server::new(script, Dialect::Postgres).expect("a database").describe("vacuum").expect("a record");
    assert!(record.parameters.is_empty() && record.columns.is_empty());
}

#[test]
fn mysql_says_it_all_with_the_query() {
    let columns = vec![Shape::MySql("id".into(), "int unsigned".into(), false)];
    let described = Described { parameters: vec![0, 0], columns };
    let script = Script { described, rows: vec![rows(&[&["8.4.3"]])], ..Script::default() };
    let record = Server::new(script, Dialect::MySql).expect("a database").describe("select id").expect("a record");
    assert_eq!(record.parameters, ["", ""]);
    assert_eq!(record.columns, [column("id", "int unsigned", false)]);
}

#[test]
fn the_tables_have_their_columns_in_order() {
    let found = [
        &["homes", "city", "text", "true"][..],
        &["users", "id", "bigint", "false"],
        &["users", "name", "text", "false"],
    ];
    let script = Script { rows: vec![rows(&[&["17.2"]]), rows(&found)], ..Script::default() };
    let mut db = Server::new(script, Dialect::Postgres).expect("a database");
    db.migrate("create table users ()").expect("a migration");
    let column =
        |name: &str, kind: &str, is_nullable| TableColumn { name: name.into(), kind: kind.into(), is_nullable };
    let homes = Table { name: "homes".into(), columns: vec![column("city", "text", true)] };
    let users = vec![column("id", "bigint", false), column("name", "text", false)];
    assert_eq!(db.tables().expect("the tables"), [homes, Table { name: "users".into(), columns: users }]);
}

fn definition(kind: &str, table: &str, name: &str, text: &str) -> Definition {
    Definition { kind: kind.into(), table: table.into(), name: name.into(), text: text.into() }
}

#[test]
fn postgres_gives_what_its_database_has() {
    let table = &["table", "", "users", ""][..];
    let mut answers = vec![rows(&[&["17.2"]])];
    // The tables are in the fifth query, and the columns after the ten of them.
    answers.extend((0..10).map(|at| if at == 4 { rows(&[table]) } else { Vec::new() }));
    answers.push(rows(&[&["users", "id", "bigint", "", "a", "", "true"]]));
    let script = Script { rows: answers, ..Script::default() };
    let found = Server::new(script, Dialect::Postgres).expect("a database").schema().expect("a schema");
    let Schema::Postgres(found) = found else { panic!("a schema of PostgreSQL") };
    assert_eq!(found.definitions, [definition("table", "", "users", "")]);
    let id = Kept {
        table: "users".into(),
        name: "id".into(),
        kind: "bigint".into(),
        identity: "a".into(),
        is_required: true,
        ..Kept::default()
    };
    assert_eq!(found.columns, [id]);
}

#[test]
fn mysql_gives_the_statements_of_its_database() {
    // The server keeps the `;` that followed it.
    let made = "CREATE DEFINER=`root`@`%` FUNCTION `f`() RETURNS int RETURN 1;";
    let script = Script {
        rows: vec![
            rows(&[&["8.4.3"]]),
            rows(&[&["function", "f"], &["table", "a`b"]]),
            rows(&[&["f", "STRICT_TRANS_TABLES", made, "utf8mb4"]]),
            rows(&[&["a`b", "CREATE TABLE `a``b` (`id` int)"]]),
            rows(&[&["view", "", "v", "create view `v` as select 1", "0"]]),
        ],
        ..Script::default()
    };
    let asked = script.asked.clone();
    let found = Server::new(script, Dialect::MySql).expect("a database").schema().expect("a schema");
    let expected = vec![
        definition("function", "", "f", "CREATE FUNCTION `f`() RETURNS int RETURN 1"),
        definition("table", "", "a`b", "CREATE TABLE `a``b` (`id` int)"),
        definition("view", "", "v", "create view `v` as select 1"),
    ];
    assert_eq!(found, Schema::MySql(expected));
    assert_eq!(asked.borrow()[3], "show create table `a``b`");
}
