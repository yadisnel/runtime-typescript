//! The tables of a program, whatever library declares them: their statements in SQL and their types in rt.

use std::collections::BTreeSet;
use std::fmt::Write as _;

/// The database of a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Postgres,
    Mysql,
    Sqlite,
}

/// What a column has for the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Integer,
    Float,
    Boolean,
    /// A `Date`. Without its zone the library reads it in UTC.
    Moment {
        has_zone: bool,
    },
    /// A number that the library gives as a text.
    Digits,
    /// One of some texts.
    Choice(Vec<String>),
    /// One that the library reads and rt does not read alike.
    Other,
}

#[derive(Clone, Debug)]
pub struct Column {
    /// Its name in the program and in the database.
    pub field: String,
    pub name: String,
    pub kind: Kind,
    /// Its type in SQL.
    pub sql: String,
    pub is_required: bool,
    /// Its default in SQL.
    pub default: Option<String>,
}

/// Columns with a name together, by their places in the table.
#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    pub columns: Vec<usize>,
}

/// A key of another table.
#[derive(Clone, Debug)]
pub struct Foreign {
    pub own: Named,
    pub table: String,
    pub columns: Vec<String>,
    /// What follows it in SQL, such as `on delete cascade`.
    pub actions: String,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    /// Its name in the database.
    pub name: String,
    /// The one of its type in the program.
    pub model: String,
    pub columns: Vec<Column>,
    pub primary: Vec<usize>,
    /// The name of the constraint of its key, when the library gives it one.
    pub primary_name: Option<String>,
    pub uniques: Vec<Named>,
    /// Whether the library makes its unique constraints as indexes.
    pub has_unique_indexes: bool,
    pub indexes: Vec<Named>,
    pub foreign: Vec<Foreign>,
}

/// An enum of PostgreSQL.
#[derive(Clone, Debug)]
pub struct Choices {
    pub name: String,
    pub values: Vec<String>,
}

impl Dialect {
    /// A name between the quotes of the database.
    pub fn quoted(self, name: &str) -> String {
        let quote = if self == Self::Mysql { '`' } else { '"' };
        let own = name.replace(quote, &format!("{quote}{quote}"));
        format!("{quote}{own}{quote}")
    }

    fn list<'n>(self, names: impl Iterator<Item = &'n str>) -> String {
        names.map(|name| self.quoted(name)).collect::<Vec<_>>().join(", ")
    }
}

/// A text of SQL in a template, whose end is the quote of MySQL.
pub fn in_template(text: &str) -> String {
    text.replace('`', "\\`")
}

/// A text in SQL.
pub fn text(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

impl Column {
    /// What a query selects to read it, with its name in the program.
    pub fn read(&self, dialect: Dialect, table: Option<&str>) -> String {
        let name = dialect.quoted(&self.name);
        let own = table.map_or_else(|| name.clone(), |table| format!("{}.{name}", dialect.quoted(table)));
        let read = match (&self.kind, dialect) {
            (Kind::Moment { has_zone: false }, Dialect::Postgres) => format!("{own} at time zone 'UTC'"),
            (Kind::Digits, Dialect::Postgres) => format!("{own}::text"),
            _ => own.clone(),
        };
        if read == own && self.name == self.field { own } else { format!("{read} as {}", dialect.quoted(&self.field)) }
    }

    /// A value of the program for it.
    pub fn written(&self, dialect: Dialect, value: &str) -> String {
        match (&self.kind, dialect) {
            (Kind::Moment { has_zone: false }, Dialect::Postgres) => {
                format!("(${{{value}}}::timestamptz at time zone 'UTC')")
            }
            (Kind::Digits, Dialect::Postgres) => format!("${{{value}}}::text::numeric"),
            _ => format!("${{{value}}}"),
        }
    }

    /// Whether rt reads it and writes it as the library does.
    pub fn is_alike(&self, dialect: Dialect) -> bool {
        match self.kind {
            Kind::Other => false,
            Kind::Moment { .. } | Kind::Digits => dialect == Dialect::Postgres,
            _ => true,
        }
    }

    /// Its type in rt.
    pub fn ty(&self) -> String {
        let own = match &self.kind {
            Kind::Text | Kind::Digits => "string".to_owned(),
            Kind::Integer | Kind::Float => "number".to_owned(),
            Kind::Boolean => "boolean".to_owned(),
            Kind::Moment { .. } => "Date".to_owned(),
            Kind::Choice(values) => values.iter().map(|own| format!("{own:?}")).collect::<Vec<_>>().join(" | "),
            Kind::Other => "unknown".to_owned(),
        };
        if self.is_required { own } else { format!("{own} | null") }
    }
}

impl Table {
    pub fn column(&self, field: &str) -> Option<&Column> {
        self.columns.iter().find(|own| own.field == field)
    }

    /// The interface of its rows.
    pub fn interface(&self) -> String {
        let fields = self.columns.iter().fold(String::new(), |mut out, own| {
            // A `String` takes every text.
            let _ = writeln!(out, "  {}: {};", own.field, own.ty());
            out
        });
        format!("export interface {} {{\n{fields}}}\n", self.model)
    }

    fn names<'t>(&'t self, columns: &'t [usize]) -> impl Iterator<Item = &'t str> {
        columns.iter().map(|at| self.columns[*at].name.as_str())
    }

    /// `create table` with its constraints.
    fn created(&self, dialect: Dialect) -> String {
        let mut lines: Vec<String> = self.columns.iter().map(|own| own.declared(dialect)).collect();
        // SQLite numbers the rows only with the key in its column.
        let is_inside = |own: &Column| own.sql.contains("primary key");
        if !self.primary.is_empty() && !self.columns.iter().any(is_inside) {
            let name = self.primary_name.as_ref().map(|name| format!("constraint {} ", dialect.quoted(name)));
            let columns = dialect.list(self.names(&self.primary));
            lines.push(format!("{}primary key ({columns})", name.unwrap_or_default()));
        }
        if !self.has_unique_indexes {
            let unique = |own: &Named| {
                format!("constraint {} unique ({})", dialect.quoted(&own.name), dialect.list(self.names(&own.columns)))
            };
            lines.extend(self.uniques.iter().map(unique));
        }
        lines.extend(self.foreign.iter().map(|key| {
            let columns = dialect.list(self.names(&key.own.columns));
            let to = dialect.list(key.columns.iter().map(String::as_str));
            let (name, table) = (dialect.quoted(&key.own.name), dialect.quoted(&key.table));
            format!("constraint {name} foreign key ({columns}) references {table} ({to}){}", key.actions)
        }));
        format!("create table {} (\n  {}\n);\n", dialect.quoted(&self.name), lines.join(",\n  "))
    }

    /// Its indexes.
    fn indexed(&self, dialect: Dialect) -> String {
        let uniques = self.uniques.iter().filter(|_| self.has_unique_indexes).map(|own| ("unique ", own));
        let all = uniques.chain(self.indexes.iter().map(|own| ("", own)));
        all.fold(String::new(), |mut out, (word, own)| {
            let (name, table) = (dialect.quoted(&own.name), dialect.quoted(&self.name));
            let columns = dialect.list(self.names(&own.columns));
            // A `String` takes every text.
            let _ = writeln!(out, "create {word}index {name} on {table} ({columns});");
            out
        })
    }
}

impl Column {
    fn declared(&self, dialect: Dialect) -> String {
        let required = if self.is_required && !self.sql.contains("primary key") { " not null" } else { "" };
        let default = self.default.as_ref().map(|own| format!(" default {own}")).unwrap_or_default();
        format!("{} {}{required}{default}", dialect.quoted(&self.name), self.sql)
    }
}

/// The migration that makes the tables; nothing when two of them need each other.
pub fn migration(tables: &[Table], enums: &[Choices], dialect: Dialect) -> Option<String> {
    let mut parts = Vec::new();
    for own in enums {
        let values: Vec<String> = own.values.iter().map(|value| text(value)).collect();
        parts.push(format!("create type {} as enum ({});\n", dialect.quoted(&own.name), values.join(", ")));
    }
    let mut made: BTreeSet<&str> = BTreeSet::new();
    let mut waiting: Vec<&Table> = tables.iter().collect();
    // A table goes after those that it has a key of.
    while !waiting.is_empty() {
        let is_ready =
            |own: &&Table| own.foreign.iter().all(|key| key.table == own.name || made.contains(key.table.as_str()));
        let (ready, rest): (Vec<&Table>, Vec<&Table>) = waiting.iter().copied().partition(is_ready);
        if ready.is_empty() {
            return None;
        }
        parts.extend(ready.iter().map(|own| own.created(dialect) + &own.indexed(dialect)));
        made.extend(ready.iter().map(|own| own.name.as_str()));
        waiting = rest;
    }
    Some(parts.join("\n"))
}
