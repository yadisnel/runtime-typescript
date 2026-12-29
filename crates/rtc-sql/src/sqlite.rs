//! The scratch database of SQLite, which is in memory.

use std::collections::BTreeMap;
use std::path::Path;

use rt_sqlite::{Connection, Options, Value};

use crate::diff::{Definition, Schema};
use crate::kinds::Dialect;
use crate::outer::Outer;
use crate::records::{Column, Record};
use crate::scratch::{Refused, Scratch, Table, TableColumn};

/// The scratch database.
#[derive(Debug)]
pub struct Sqlite {
    db: Connection,
    version: String,
    /// The columns of each table that a query asked about, by their names in small letters.
    known: BTreeMap<String, Vec<TableColumn>>,
}

fn refused(error: rt_sqlite::Error) -> Refused {
    let is_unknown = ["no such column", "no such table"].iter().any(|start| error.message.starts_with(start));
    Refused { message: error.message, offset: error.offset, is_unknown }
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn number(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Integer(number)) => *number,
        _ => 0,
    }
}

impl Sqlite {
    /// A database without tables.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    pub fn new() -> Result<Self, Refused> {
        let options = Options { create: true, ..Options::default() };
        let mut db = Connection::open(Path::new(":memory:"), options).map_err(refused)?;
        let rows = db.query("select sqlite_version()", &[]).map_err(refused)?;
        let version = text(rows.first().and_then(|row| row.first()));
        Ok(Self { db, version, known: BTreeMap::new() })
    }

    fn columns(&mut self, table: &str) -> Result<Vec<TableColumn>, Refused> {
        let key = table.to_lowercase();
        if let Some(known) = self.known.get(&key) {
            return Ok(known.clone());
        }
        let query = "select name, type, \"notnull\", pk from pragma_table_info(?)";
        let rows = self.db.query(query, &[Value::Text(table.to_owned())]).map_err(refused)?;
        let keys = rows.iter().filter(|row| number(row.get(3)) > 0).count();
        let columns: Vec<TableColumn> = rows
            .iter()
            .map(|row| {
                let kind = text(row.get(1));
                // The other keys of SQLite can be `NULL`.
                let is_row_id = keys == 1 && number(row.get(3)) > 0 && kind.eq_ignore_ascii_case("integer");
                TableColumn { name: text(row.first()), is_nullable: number(row.get(2)) == 0 && !is_row_id, kind }
            })
            .collect();
        self.known.insert(key, columns.clone());
        Ok(columns)
    }

    /// Whether a column can be `NULL`. Of an expression SQLite says nothing, and nothing is said against its field.
    fn is_nullable(&mut self, column: &rt_sqlite::Column, outer: &Outer) -> Result<bool, Refused> {
        let (Some(table), Some(origin)) = (&column.table, &column.origin) else { return Ok(false) };
        if outer.has(table) {
            return Ok(true);
        }
        let columns = self.columns(table)?;
        Ok(columns.iter().find(|one| one.name.eq_ignore_ascii_case(origin)).is_some_and(|one| one.is_nullable))
    }

    /// The statements that made what the database has, in the order that makes them again.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    pub fn definitions(&mut self) -> Result<Vec<Definition>, Refused> {
        let query = "select type, name, tbl_name, sql from sqlite_schema where sql is not null order by rowid";
        let rows = self.db.query(query, &[]).map_err(refused)?;
        let definition = |row: &Vec<Value>| Definition {
            kind: text(row.first()),
            name: text(row.get(1)),
            table: text(row.get(2)),
            text: text(row.get(3)),
        };
        // SQLite makes the tables with this start.
        Ok(rows.iter().map(definition).filter(|one| !one.name.starts_with("sqlite_")).collect())
    }
}

impl Scratch for Sqlite {
    fn migrate(&mut self, text: &str) -> Result<(), Refused> {
        self.known.clear();
        self.db.script(text).map_err(refused)
    }

    fn describe(&mut self, text: &str) -> Result<Record, Refused> {
        let statement = self.db.prepare(text).map_err(refused)?;
        let (given, parameters) = (statement.columns(), statement.parameters());
        self.db.finish(statement);
        let outer = Outer::of(text);
        let mut columns = Vec::new();
        for column in given {
            let is_nullable = self.is_nullable(&column, &outer)?;
            columns.push(Column { name: column.name, kind: column.kind.unwrap_or_default(), is_nullable });
        }
        Ok(Record {
            text: text.to_owned(),
            dialect: Dialect::Sqlite,
            version: self.version.clone(),
            // A parameter of SQLite takes a value of any type.
            parameters: vec![String::new(); parameters],
            columns,
        })
    }

    fn schema(&mut self) -> Result<Schema, Refused> {
        self.definitions().map(Schema::Sqlite)
    }

    fn tables(&mut self) -> Result<Vec<Table>, Refused> {
        let mut names: Vec<String> =
            self.definitions()?.into_iter().filter(|one| one.kind == "table").map(|one| one.name).collect();
        names.sort_unstable();
        names.into_iter().map(|name| Ok(Table { columns: self.columns(&name)?, name })).collect()
    }
}
