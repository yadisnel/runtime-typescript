//! The types of the databases and the types of a program that hold them (`contracts/type-mapping.md`).

use std::fmt;

/// The database of a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// PostgreSQL.
    Postgres,
    /// MySQL and MariaDB.
    MySql,
    /// SQLite.
    Sqlite,
}

impl Dialect {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::Postgres, Self::MySql, Self::Sqlite];

    /// Its name in a record.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::MySql => "mysql",
            Self::Sqlite => "sqlite",
        }
    }

    /// The one with a name.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|dialect| dialect.name() == name)
    }
}

/// A type of a program that a column or a parameter has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `boolean`
    Boolean,
    /// `i32`
    I32,
    /// `i64`
    I64,
    /// `f64`
    F64,
    /// `decimal`
    Decimal,
    /// `bigint`
    BigInt,
    /// `string`
    String,
    /// `Bytes`
    Bytes,
    /// `Timestamp`
    Timestamp,
    /// `PlainDate`
    PlainDate,
    /// `PlainTime`
    PlainTime,
    /// `PlainDateTime`
    PlainDateTime,
    /// `JsonValue`, and the types of objects.
    Json,
    /// A list.
    Array(Box<Kind>),
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Boolean => "boolean",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::F64 => "f64",
            Self::Decimal => "decimal",
            Self::BigInt => "bigint",
            Self::String => "string",
            Self::Bytes => "Bytes",
            Self::Timestamp => "Timestamp",
            Self::PlainDate => "PlainDate",
            Self::PlainTime => "PlainTime",
            Self::PlainDateTime => "PlainDateTime",
            Self::Json => "JsonValue",
            Self::Array(item) => return write!(f, "{item}[]"),
        })
    }
}

/// The types of a program that hold every value of the type `name` of a database, the one of the inferred rows first.
/// It is nothing for a type that this does not know, which any type of a program can try.
#[must_use]
pub fn kinds_of(dialect: Dialect, name: &str) -> Option<Vec<Kind>> {
    let name = name.trim().to_ascii_lowercase();
    match dialect {
        Dialect::Postgres => of_postgres(&name),
        Dialect::MySql => of_mysql(&name),
        Dialect::Sqlite => of_sqlite(&name),
    }
}

/// The name of a type without what follows it between brackets: `varchar` of `varchar(10)`.
fn bare(name: &str) -> &str {
    name.split('(').next().unwrap_or(name).trim()
}

fn of_postgres(name: &str) -> Option<Vec<Kind>> {
    if let Some(item) = name.strip_suffix("[]") {
        let items = of_postgres(item)?;
        return Some(items.into_iter().map(|item| Kind::Array(Box::new(item))).collect());
    }
    Some(match bare(name) {
        "boolean" => vec![Kind::Boolean],
        "smallint" | "integer" => vec![Kind::I32, Kind::I64, Kind::F64, Kind::Decimal, Kind::BigInt],
        "bigint" | "oid" => vec![Kind::I64, Kind::Decimal, Kind::BigInt],
        "real" | "double precision" => vec![Kind::F64],
        "numeric" => vec![Kind::Decimal],
        "text" | "character varying" | "character" | "name" | "citext" | "uuid" | "\"char\"" => vec![Kind::String],
        "bytea" => vec![Kind::Bytes],
        "timestamp with time zone" => vec![Kind::Timestamp, Kind::String],
        "timestamp without time zone" => vec![Kind::PlainDateTime, Kind::String],
        "date" => vec![Kind::PlainDate, Kind::String],
        "time without time zone" => vec![Kind::PlainTime, Kind::String],
        "json" | "jsonb" => vec![Kind::Json, Kind::String],
        _ => return None,
    })
}

fn of_mysql(name: &str) -> Option<Vec<Kind>> {
    let is_unsigned = name.contains("unsigned");
    let name = name.split(" unsigned").next().unwrap_or(name);
    Some(match (bare(name), is_unsigned) {
        ("tinyint", false) if name == "tinyint(1)" => vec![Kind::Boolean, Kind::I32, Kind::I64],
        ("tinyint" | "smallint" | "mediumint" | "year", _) | ("int", false) => {
            vec![Kind::I32, Kind::I64, Kind::F64, Kind::Decimal, Kind::BigInt]
        }
        ("int", true) => vec![Kind::I64, Kind::F64, Kind::Decimal, Kind::BigInt],
        ("bigint", false) => vec![Kind::I64, Kind::Decimal, Kind::BigInt],
        ("bigint", true) => vec![Kind::BigInt, Kind::Decimal],
        ("float" | "double", _) => vec![Kind::F64],
        ("decimal", _) => vec![Kind::Decimal],
        ("char" | "varchar" | "tinytext" | "text" | "mediumtext" | "longtext" | "enum" | "set", _) => {
            vec![Kind::String]
        }
        ("binary" | "varbinary" | "tinyblob" | "blob" | "mediumblob" | "longblob" | "bit", _) => vec![Kind::Bytes],
        ("timestamp", _) => vec![Kind::Timestamp, Kind::String],
        ("datetime", _) => vec![Kind::PlainDateTime, Kind::String],
        ("date", _) => vec![Kind::PlainDate, Kind::String],
        ("time", _) => vec![Kind::PlainTime, Kind::String],
        ("json", _) => vec![Kind::Json, Kind::String],
        _ => return None,
    })
}

/// SQLite has no types for what it keeps as text, so a column that says `text` can hold any of those. The names of the
/// others follow the rules of its affinities.
fn of_sqlite(name: &str) -> Option<Vec<Kind>> {
    let texts = [
        Kind::Decimal,
        Kind::BigInt,
        Kind::Timestamp,
        Kind::PlainDate,
        Kind::PlainTime,
        Kind::PlainDateTime,
        Kind::Json,
    ];
    let has = |piece: &str| name.contains(piece);
    Some(match bare(name) {
        "" => return None,
        "boolean" | "bool" => vec![Kind::Boolean],
        "timestamp" => vec![Kind::Timestamp, Kind::String],
        "datetime" => vec![Kind::PlainDateTime, Kind::Timestamp, Kind::String],
        "date" => vec![Kind::PlainDate, Kind::String],
        "time" => vec![Kind::PlainTime, Kind::String],
        "json" => vec![Kind::Json, Kind::String],
        _ if has("int") => vec![Kind::I64, Kind::I32, Kind::Boolean, Kind::F64, Kind::Decimal, Kind::BigInt],
        _ if has("char") || has("clob") || has("text") => [Kind::String].into_iter().chain(texts).collect(),
        _ if has("blob") => vec![Kind::Bytes],
        _ if has("real") || has("floa") || has("doub") => vec![Kind::F64],
        "numeric" | "decimal" => vec![Kind::Decimal, Kind::F64, Kind::I64],
        _ => return None,
    })
}

/// Whether a field of the type `field` holds a value of the type `column`, whose values are those of `kinds`. The
/// items of a list of MySQL and SQLite are in a JSON text, so only the program knows them.
#[must_use]
pub fn holds(kinds: &[Kind], field: &Kind) -> bool {
    kinds.contains(field) || (matches!(field, Kind::Array(_)) && kinds.contains(&Kind::Json))
}
