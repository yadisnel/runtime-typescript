//! The scratch databases of the servers, over a connection that somebody else opens (FR-012).

mod mysql;
mod postgres;
mod postgres_schema;

use crate::diff::Schema;
use crate::kinds::Dialect;
use crate::records::Record;
use crate::scratch::{Refused, Scratch, Table, TableColumn};

/// A column of a result, as a server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Of PostgreSQL: its name, the number of its type, and the number of its table and its place there, or zeros.
    Postgres(String, u32, u32, i16),
    /// Of MySQL, which says it all: its name, the name of its type and whether it can be `NULL`.
    MySql(String, String, bool),
}

/// What a server says of a query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Described {
    /// The numbers of the types of its parameters. Those of MySQL are 0, because it says none.
    pub parameters: Vec<u32>,
    /// Its columns.
    pub columns: Vec<Shape>,
}

/// A connection to a scratch database.
pub trait Connection {
    /// Runs the statements of a text.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn script(&mut self, text: &str) -> Result<(), Refused>;
    /// What the server says of a query, which does not run.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn describe(&mut self, text: &str) -> Result<Described, Refused>;
    /// The rows of a query whose columns are texts.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    fn rows(&mut self, text: &str) -> Result<Vec<Vec<String>>, Refused>;
}

/// The scratch database of a server.
#[derive(Debug)]
pub struct Server<C> {
    connection: C,
    dialect: Dialect,
    version: String,
}

impl<C: Connection> Server<C> {
    /// A database without tables over its connection. `dialect` is that of the server.
    ///
    /// # Errors
    ///
    /// [`Refused`]
    pub fn new(mut connection: C, dialect: Dialect) -> Result<Self, Refused> {
        let query = if dialect == Dialect::Postgres { postgres::VERSION } else { mysql::VERSION };
        let version = connection.rows(query)?.into_iter().flatten().next().unwrap_or_default();
        Ok(Self { connection, dialect, version })
    }
}

/// The tables of rows that have the name of a table, that of a column, its type, and `true` when it can be `NULL`.
fn tables(rows: Vec<Vec<String>>) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    for row in rows {
        let Ok([table, name, kind, is_nullable]) = <[String; 4]>::try_from(row) else { continue };
        let column = TableColumn { name, kind, is_nullable: is_nullable == "true" };
        match tables.last_mut().filter(|last| last.name == table) {
            Some(last) => last.columns.push(column),
            None => tables.push(Table { name: table, columns: vec![column] }),
        }
    }
    tables
}

impl<C: Connection> Scratch for Server<C> {
    fn migrate(&mut self, text: &str) -> Result<(), Refused> {
        self.connection.script(text)
    }

    fn describe(&mut self, text: &str) -> Result<Record, Refused> {
        let described = self.connection.describe(text)?;
        let (parameters, columns) = match self.dialect {
            Dialect::Postgres => postgres::named(&mut self.connection, text, &described)?,
            _ => mysql::named(described),
        };
        Ok(Record { text: text.to_owned(), dialect: self.dialect, version: self.version.clone(), parameters, columns })
    }

    fn schema(&mut self) -> Result<Schema, Refused> {
        if self.dialect == Dialect::Postgres {
            return postgres_schema::schema(&mut self.connection).map(Schema::Postgres);
        }
        mysql::schema(&mut self.connection).map(Schema::MySql)
    }

    fn tables(&mut self) -> Result<Vec<Table>, Refused> {
        let query = if self.dialect == Dialect::Postgres { postgres::tables() } else { mysql::TABLES.to_owned() };
        self.connection.rows(&query).map(tables)
    }
}
